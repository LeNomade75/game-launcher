//! Native macOS screen and system-audio capture using ScreenCaptureKit.
//!
//! ScreenCaptureKit callbacks are kept lightweight: frames and PCM samples are
//! copied into a bounded channel, then written to FFmpeg's named-pipe inputs
//! by a dedicated worker. FFmpeg remains responsible for the existing rolling
//! MPEG-TS segment buffer and MP4 clip exports.

use screencapturekit::cm::CMSampleBufferExt;
use screencapturekit::cv::CVPixelBufferLockFlags;
use screencapturekit::prelude::*;
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const FIFO_OPEN_TIMEOUT: Duration = Duration::from_secs(12);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const AUDIO_SAMPLE_RATE: u32 = 48_000;
const AUDIO_CHANNELS: u32 = 2;

/// Returns an even-sized capture resolution while preserving the display aspect ratio.
pub fn display_dimensions(resolution: &str) -> Result<(u32, u32), String> {
    let content = SCShareableContent::get().map_err(|error| {
        format!(
            "Autorisation macOS requise : ouvrez Réglages Système > Confidentialité et sécurité > Enregistrement de l’écran, autorisez Game Launcher, quittez-le complètement puis relancez-le. Détail : {error}"
        )
    })?;
    let display = content
        .displays()
        .into_iter()
        .next()
        .ok_or_else(|| "Aucun écran macOS disponible pour le Replay.".to_string())?;
    let source_width = display.width().max(2);
    let source_height = display.height().max(2);
    let target_height = match resolution {
        "720p" => 720,
        "1080p" => 1080,
        "1440p" => 1440,
        _ => source_height,
    };
    let scale = (target_height as f64 / source_height as f64).min(1.0);
    let width = ((source_width as f64 * scale).round() as u32).max(2) & !1;
    let height = ((source_height as f64 * scale).round() as u32).max(2) & !1;
    Ok((width, height))
}

enum CapturePacket {
    Video(Vec<u8>),
    Audio(Vec<u8>),
}

pub struct MacCapturePipes {
    video: PathBuf,
    audio: Option<PathBuf>,
}

impl MacCapturePipes {
    pub fn create(buffer_dir: &Path, with_audio: bool) -> Result<Self, String> {
        let video = buffer_dir.join("macos_video.pipe");
        let audio = with_audio.then(|| buffer_dir.join("macos_audio.pipe"));
        create_fifo(&video)?;
        if let Some(path) = &audio {
            if let Err(error) = create_fifo(path) {
                let _ = fs::remove_file(&video);
                return Err(error);
            }
        }
        Ok(Self { video, audio })
    }

    pub fn video_path(&self) -> &Path {
        &self.video
    }

    pub fn audio_path(&self) -> Option<&Path> {
        self.audio.as_deref()
    }
}

impl Drop for MacCapturePipes {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.video);
        if let Some(path) = &self.audio {
            let _ = fs::remove_file(path);
        }
    }
}

fn create_fifo(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path)
            .map_err(|error| format!("Suppression de l'ancien tube de capture impossible : {error}"))?;
    }
    let path_c = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| "Chemin de tube macOS invalide.".to_string())?;
    let result = unsafe { libc::mkfifo(path_c.as_ptr(), 0o600) };
    if result != 0 {
        return Err(format!(
            "Création du tube de capture macOS impossible : {}",
            io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn open_fifo_writer(path: &Path, stopping: &AtomicBool) -> io::Result<File> {
    let started = Instant::now();
    loop {
        if stopping.load(Ordering::Acquire) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "capture annulée"));
        }
        let mut options = OpenOptions::new();
        options.write(true).custom_flags(libc::O_NONBLOCK);
        match options.open(path) {
            Ok(file) => {
                let fd = file.as_raw_fd();
                let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
                if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags & !libc::O_NONBLOCK) } < 0 {
                    return Err(io::Error::last_os_error());
                }
                return Ok(file);
            }
            Err(error)
                if matches!(
                    error.raw_os_error(),
                    Some(libc::ENXIO) | Some(libc::ENOENT) | Some(libc::EINTR)
                ) =>
            {
                if started.elapsed() >= FIFO_OPEN_TIMEOUT {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!("FFmpeg n'a pas ouvert le tube {} à temps", path.display()),
                    ));
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(error) => return Err(error),
        }
    }
}

fn writer_loop(
    video_path: PathBuf,
    audio_path: Option<PathBuf>,
    receiver: Receiver<CapturePacket>,
    stopping: Arc<AtomicBool>,
    fps: u32,
    ready: mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let mut video = match open_fifo_writer(&video_path, &stopping) {
        Ok(file) => file,
        Err(error) => {
            let message = format!("Ouverture du flux vidéo macOS impossible : {error}");
            let _ = ready.send(Err(message.clone()));
            return Err(message);
        }
    };
    let mut audio = if let Some(path) = audio_path {
        match open_fifo_writer(&path, &stopping) {
            Ok(file) => Some(file),
            Err(error) => {
                let message = format!("Ouverture du flux audio macOS impossible : {error}");
                let _ = ready.send(Err(message.clone()));
                return Err(message);
            }
        }
    } else {
        None
    };

    let _ = ready.send(Ok(()));
    let frame_interval = Duration::from_secs_f64(1.0 / fps.max(1) as f64);
    let mut next_frame = Instant::now();
    let mut latest_frame: Option<Vec<u8>> = None;
    loop {
        let wait = next_frame.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(wait) {
            Ok(CapturePacket::Video(bytes)) => latest_frame = Some(bytes),
            Ok(CapturePacket::Audio(bytes)) => {
                if let Some(writer) = audio.as_mut() {
                    if let Err(error) = writer.write_all(&bytes) {
                        if stopping.load(Ordering::Acquire) {
                            break;
                        }
                        return Err(format!("Écriture du flux audio macOS impossible : {error}"));
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        // ScreenCaptureKit may report idle frames without pixel data. Repeat the
        // latest complete frame at a constant frame rate so rawvideo timestamps
        // stay aligned with the continuous audio stream.
        let now = Instant::now();
        if now >= next_frame {
            if let Some(frame) = latest_frame.as_ref() {
                if let Err(error) = video.write_all(frame) {
                    if stopping.load(Ordering::Acquire) {
                        break;
                    }
                    return Err(format!("Écriture du flux vidéo macOS impossible : {error}"));
                }
            }
            while next_frame <= now {
                next_frame += frame_interval;
            }
        }
    }
    Ok(())
}

struct ScreenCaptureHandler {
    sender: SyncSender<CapturePacket>,
    expected_width: usize,
    expected_height: usize,
}

impl SCStreamOutputTrait for ScreenCaptureHandler {
    fn did_output_sample_buffer(&self, sample: CMSampleBuffer, output_type: SCStreamOutputType) {
        match output_type {
            SCStreamOutputType::Screen => {
                let Some(pixel_buffer) = sample.pixel_buffer() else {
                    return;
                };
                if pixel_buffer.width() != self.expected_width
                    || pixel_buffer.height() != self.expected_height
                {
                    return;
                }
                let Ok(guard) = pixel_buffer.lock(CVPixelBufferLockFlags::READ_ONLY) else {
                    return;
                };
                // ScreenCaptureKit emits bi-planar 4:2:0 (NV12) so we avoid
                // expanding every frame to 32-bit BGRA before hardware encoding.
                if pixel_buffer.plane_count() < 2 {
                    return;
                }
                let y_stride = guard.bytes_per_row_of_plane(0);
                let uv_stride = guard.bytes_per_row_of_plane(1);
                let Some(y_data) = (unsafe { guard.plane_data(0) }) else {
                    return;
                };
                let Some(uv_data) = (unsafe { guard.plane_data(1) }) else {
                    return;
                };
                let uv_height = self.expected_height / 2;
                if y_stride < self.expected_width
                    || uv_stride < self.expected_width
                    || y_data.len() < y_stride.saturating_mul(self.expected_height)
                    || uv_data.len() < uv_stride.saturating_mul(uv_height)
                {
                    return;
                }

                let mut packed = Vec::with_capacity(
                    self.expected_width
                        .saturating_mul(self.expected_height)
                        .saturating_mul(3)
                        / 2,
                );
                for row in 0..self.expected_height {
                    let start = row.saturating_mul(y_stride);
                    packed.extend_from_slice(&y_data[start..start + self.expected_width]);
                }
                for row in 0..uv_height {
                    let start = row.saturating_mul(uv_stride);
                    packed.extend_from_slice(&uv_data[start..start + self.expected_width]);
                }
                let _ = self.sender.try_send(CapturePacket::Video(packed));
            }
            SCStreamOutputType::Audio => {
                if let Some(bytes) = audio_sample_to_f32_stereo(&sample) {
                    let _ = self.sender.try_send(CapturePacket::Audio(bytes));
                }
            }
            _ => {}
        }
    }
}

fn audio_sample_to_f32_stereo(sample: &CMSampleBuffer) -> Option<Vec<u8>> {
    let format = sample.format_description()?;
    if !format.is_pcm() {
        return None;
    }
    let bits = format.audio_bits_per_channel()?;
    if !matches!(bits, 8 | 16 | 24 | 32 | 64) {
        return None;
    }
    let bytes_per_sample = (bits / 8) as usize;
    let is_float = format.audio_is_float();
    let big_endian = format.audio_is_big_endian();
    let list = sample.audio_buffer_list().ok()?;
    // Use borrowed AudioBuffer entries so channel-count metadata remains available.
    let buffers: Vec<_> = (0..list.num_buffers())
        .filter_map(|index| list.get(index))
        .collect();
    if buffers.is_empty() {
        return None;
    }

    let read_value = |data: &[u8], offset: usize| -> Option<f32> {
        let end = offset.checked_add(bytes_per_sample)?;
        let slice = data.get(offset..end)?;
        let mut local = [0u8; 8];
        if big_endian {
            for (dst, src) in local[..bytes_per_sample].iter_mut().zip(slice.iter().rev()) {
                *dst = *src;
            }
        } else {
            local[..bytes_per_sample].copy_from_slice(slice);
        }

        if is_float {
            return match bits {
                32 => Some(f32::from_le_bytes(local[..4].try_into().ok()?)),
                64 => Some(f64::from_le_bytes(local) as f32),
                _ => None,
            };
        }

        let signed_value = match bits {
            8 => (local[0] as i8) as i64,
            16 => i16::from_le_bytes(local[..2].try_into().ok()?) as i64,
            24 => {
                let raw = (local[0] as i64)
                    | ((local[1] as i64) << 8)
                    | ((local[2] as i64) << 16);
                if raw & 0x0080_0000 != 0 { raw | !0x00ff_ffff } else { raw }
            }
            32 => i32::from_le_bytes(local[..4].try_into().ok()?) as i64,
            64 => i64::from_le_bytes(local),
            _ => return None,
        };
        let scale = (1u64.checked_shl(bits.saturating_sub(1))? as f64).max(1.0);
        Some((signed_value as f64 / scale).clamp(-1.0, 1.0) as f32)
    };

    let mut output = Vec::new();
    if buffers.len() == 1 {
        let buffer = buffers[0];
        let channels = (buffer.number_channels as usize).max(1);
        let data = buffer.data();
        let samples = data.len() / bytes_per_sample;
        for frame in 0..(samples / channels) {
            let left = read_value(data, frame * channels * bytes_per_sample)?;
            let right = if channels > 1 {
                read_value(data, (frame * channels + 1) * bytes_per_sample)?
            } else {
                left
            };
            output.extend_from_slice(&left.to_le_bytes());
            output.extend_from_slice(&right.to_le_bytes());
        }
    } else {
        let channel_counts: Vec<usize> = buffers
            .iter()
            .map(|buffer| (buffer.number_channels as usize).max(1))
            .collect();
        let frame_count = buffers
            .iter()
            .zip(channel_counts.iter())
            .map(|(buffer, channels)| buffer.data().len() / bytes_per_sample / *channels)
            .min()?;
        for frame in 0..frame_count {
            let mut first = None;
            let mut second = None;
            for (buffer, channels) in buffers.iter().zip(channel_counts.iter()) {
                let data = buffer.data();
                for channel in 0..*channels {
                    let offset = (frame * *channels + channel) * bytes_per_sample;
                    let value = read_value(data, offset)?;
                    if first.is_none() {
                        first = Some(value);
                    } else if second.is_none() {
                        second = Some(value);
                    }
                }
            }
            let left = first?;
            let right = second.unwrap_or(left);
            output.extend_from_slice(&left.to_le_bytes());
            output.extend_from_slice(&right.to_le_bytes());
        }
    }

    (!output.is_empty()).then_some(output)
}

pub struct MacCaptureSession {
    stop: Option<mpsc::Sender<()>>,
    join: Option<JoinHandle<Result<(), String>>>,
}

impl MacCaptureSession {
    pub fn start(
        pipes: MacCapturePipes,
        width: u32,
        height: u32,
        fps: u32,
        include_cursor: bool,
        child: &mut Child,
    ) -> Result<Self, String> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let join = thread::spawn(move || {
            run_capture(pipes, width, height, fps, include_cursor, stop_rx, ready_tx)
        });

        let deadline = Instant::now() + START_TIMEOUT;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                let _ = stop_tx.send(());
                let _ = join.join();
                return Err("Délai dépassé pendant l'initialisation de la capture macOS.".into());
            }

            match ready_rx.recv_timeout(remaining.min(Duration::from_millis(100))) {
                Ok(Ok(())) => {
                    return Ok(Self {
                        stop: Some(stop_tx),
                        join: Some(join),
                    });
                }
                Ok(Err(error)) => {
                    let _ = join.join();
                    return Err(error);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => match child.try_wait() {
                    Ok(Some(status)) => {
                        let _ = stop_tx.send(());
                        let _ = join.join();
                        return Err(format!(
                            "FFmpeg s'est arrêté avant d'ouvrir le tube vidéo (statut : {status})."
                        ));
                    }
                    Ok(None) => {}
                    Err(error) => {
                        let _ = stop_tx.send(());
                        let _ = join.join();
                        return Err(format!("Vérification de l'état de FFmpeg impossible : {error}"));
                    }
                },
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    let _ = stop_tx.send(());
                    let _ = join.join();
                    return Err("Le moteur de capture macOS s'est arrêté avant d'être prêt.".into());
                }
            }
        }
    }

    pub fn stop(mut self) -> Result<(), String> {
        if let Some(sender) = self.stop.take() {
            let _ = sender.send(());
        }
        match self.join.take().map(JoinHandle::join) {
            Some(Ok(result)) => result,
            Some(Err(_)) => Err("Le moteur ScreenCaptureKit s'est interrompu.".into()),
            None => Ok(()),
        }
    }
}

impl Drop for MacCaptureSession {
    fn drop(&mut self) {
        if let Some(sender) = self.stop.take() {
            let _ = sender.send(());
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn run_capture(
    pipes: MacCapturePipes,
    width: u32,
    height: u32,
    fps: u32,
    include_cursor: bool,
    stop_rx: Receiver<()>,
    ready_tx: mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let stopping = Arc::new(AtomicBool::new(false));
    // Keep callback back-pressure bounded: at 4K one NV12 frame is ~12 MB.
    let (packet_tx, packet_rx) = mpsc::sync_channel::<CapturePacket>(4);
    let (writer_ready_tx, writer_ready_rx) = mpsc::channel();

    let video_path = pipes.video.clone();
    let audio_path = pipes.audio.clone();
    let writer_stopping = Arc::clone(&stopping);
    let writer = thread::spawn(move || {
        writer_loop(video_path, audio_path, packet_rx, writer_stopping, fps, writer_ready_tx)
    });

    match writer_ready_rx.recv_timeout(FIFO_OPEN_TIMEOUT + Duration::from_secs(2)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            stopping.store(true, Ordering::Release);
            drop(packet_tx);
            let _ = writer.join();
            let _ = ready_tx.send(Err(error.clone()));
            return Err(error);
        }
        Err(error) => {
            stopping.store(true, Ordering::Release);
            drop(packet_tx);
            let _ = writer.join();
            let message = format!("Les tubes FFmpeg macOS ne sont pas prêts : {error}");
            let _ = ready_tx.send(Err(message.clone()));
            return Err(message);
        }
    }

    let stream_result = (|| -> Result<SCStream, String> {
        let content = SCShareableContent::get().map_err(|error| {
            format!(
                "Autorisation macOS requise : ouvrez Réglages Système > Confidentialité et sécurité > Enregistrement de l’écran, autorisez Game Launcher, quittez-le complètement puis relancez-le. Détail : {error}"
            )
        })?;
        let display = content
            .displays()
            .into_iter()
            .next()
            .ok_or_else(|| "Aucun écran macOS disponible pour le Replay.".to_string())?;
        let windows = content.windows();
        let own_windows: Vec<&SCWindow> = windows
            .iter()
            .filter(|window| {
                window
                    .owning_application()
                    .map(|application| application.bundle_identifier() == "com.personal.steamlauncher")
                    .unwrap_or(false)
            })
            .collect();
        let filter = SCContentFilter::create()
            .with_display(&display)
            .with_excluding_windows(&own_windows)
            .build()
            .map_err(|error| format!("Création du filtre ScreenCaptureKit impossible : {error}"))?;
        let interval = CMTime::new(1, fps as i32);
        let config = SCStreamConfiguration::new()
            .with_width(width)
            .with_height(height)
            .with_pixel_format(PixelFormat::YCbCr_420v)
            .with_minimum_frame_interval(&interval)
            .with_shows_cursor(include_cursor)
            .with_captures_audio(pipes.audio.is_some())
            .with_sample_rate(AUDIO_SAMPLE_RATE as i32)
            .with_channel_count(AUDIO_CHANNELS as i32)
            .with_excludes_current_process_audio(true);
        let mut stream = SCStream::new(&filter, &config)
            .map_err(|error| format!("Initialisation ScreenCaptureKit impossible : {error}"))?;
        let handler = ScreenCaptureHandler {
            sender: packet_tx.clone(),
            expected_width: width as usize,
            expected_height: height as usize,
        };
        stream
            .add_output_handler(handler, SCStreamOutputType::Screen)
            .map_err(|error| format!("Activation de la capture vidéo impossible : {error}"))?;
        if pipes.audio.is_some() {
            let handler = ScreenCaptureHandler {
                sender: packet_tx.clone(),
                expected_width: width as usize,
                expected_height: height as usize,
            };
            stream
                .add_output_handler(handler, SCStreamOutputType::Audio)
                .map_err(|error| format!("Activation du son système impossible : {error}"))?;
        }
        stream
            .start_capture()
            .map_err(|error| format!("Démarrage ScreenCaptureKit impossible : {error}"))?;
        Ok(stream)
    })();

    let mut stream = match stream_result {
        Ok(stream) => stream,
        Err(error) => {
            stopping.store(true, Ordering::Release);
            drop(packet_tx);
            let _ = writer.join();
            let _ = ready_tx.send(Err(error.clone()));
            return Err(error);
        }
    };

    let _ = ready_tx.send(Ok(()));
    let _ = stop_rx.recv();
    let stop_result = stream
        .stop_capture()
        .map_err(|error| format!("Arrêt ScreenCaptureKit impossible : {error}"));
    drop(stream);
    drop(packet_tx);
    stopping.store(true, Ordering::Release);
    let writer_result = match writer.join() {
        Ok(result) => result,
        Err(_) => Err("Le writer des flux ScreenCaptureKit s'est interrompu.".into()),
    };

    stop_result.and(writer_result)
}
