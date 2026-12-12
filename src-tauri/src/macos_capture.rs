//! Native macOS screen and system-audio capture using ScreenCaptureKit.
//!
//! ScreenCaptureKit callbacks are kept lightweight: frames and PCM samples are
//! copied into a bounded channel, then written to FFmpeg's named-pipe inputs
//! by a dedicated worker. FFmpeg remains responsible for the existing rolling
//! MPEG-TS segment buffer and MP4 clip exports.

use screencapturekit::cm::CMSampleBufferExt;
use screencapturekit::cv::CVPixelBufferLockFlags;
use screencapturekit::prelude::*;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::Sample;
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
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const FIFO_OPEN_TIMEOUT: Duration = Duration::from_secs(12);
const START_TIMEOUT: Duration = Duration::from_secs(20);
const AUDIO_SAMPLE_RATE: u32 = 48_000;
const AUDIO_CHANNELS: u32 = 2;

/// A selected CoreAudio input's default PCM format, shared with FFmpeg so the
/// microphone FIFO is decoded without resampling or format assumptions.
#[derive(Clone, Copy)]
pub struct MicrophoneSpec {
    pub sample_rate: u32,
    pub channels: u16,
    sample_format: cpal::SampleFormat,
}

fn find_input_device(device_name: &str) -> Result<cpal::Device, String> {
    let host = cpal::default_host();
    let devices = host
        .input_devices()
        .map_err(|error| format!("Énumération des entrées microphone impossible : {error}"))?;
    for device in devices {
        if device
            .description()
            .map(|description| description.name().eq_ignore_ascii_case(device_name))
            .unwrap_or(false)
        {
            return Ok(device);
        }
    }
    Err(format!(
        "Entrée microphone « {device_name} » introuvable. Vérifiez le périphérique dans les réglages audio de macOS."
    ))
}

/// Lists CoreAudio input devices for the microphone selector in Capture settings.
pub fn list_microphone_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for device in devices {
        if let Ok(description) = device.description() {
            let name = description.name().trim().to_string();
            if !name.is_empty() && !names.iter().any(|existing| existing == &name) {
                names.push(name);
            }
        }
    }
    names
}

pub fn microphone_spec(device_name: &str) -> Result<MicrophoneSpec, String> {
    let device = find_input_device(device_name)?;
    let config = device.default_input_config().map_err(|error| {
        format!(
            "Impossible de lire le format de l'entrée microphone « {device_name} » : {error}"
        )
    })?;
    if matches!(
        config.sample_format(),
        cpal::SampleFormat::DsdU8
            | cpal::SampleFormat::DsdU16
            | cpal::SampleFormat::DsdU32
    ) {
        return Err(format!(
            "Le format audio DSD de l'entrée microphone « {device_name} » n'est pas pris en charge."
        ));
    }
    Ok(MicrophoneSpec {
        sample_rate: config.sample_rate(),
        channels: config.channels(),
        sample_format: config.sample_format(),
    })
}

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

pub struct MacCapturePipes {
    video: PathBuf,
    audio: Option<PathBuf>,
    microphone: Option<PathBuf>,
}

impl MacCapturePipes {
    pub fn create(
        buffer_dir: &Path,
        with_audio: bool,
        with_microphone: bool,
    ) -> Result<Self, String> {
        let video = buffer_dir.join("macos_video.pipe");
        let audio = with_audio.then(|| buffer_dir.join("macos_audio.pipe"));
        let microphone = with_microphone.then(|| buffer_dir.join("macos_microphone.pipe"));
        create_fifo(&video)?;
        if let Some(path) = &audio {
            if let Err(error) = create_fifo(path) {
                let _ = fs::remove_file(&video);
                return Err(error);
            }
        }
        if let Some(path) = &microphone {
            if let Err(error) = create_fifo(path) {
                let _ = fs::remove_file(&video);
                if let Some(audio) = &audio {
                    let _ = fs::remove_file(audio);
                }
                return Err(error);
            }
        }
        Ok(Self { video, audio, microphone })
    }

    pub fn video_path(&self) -> &Path {
        &self.video
    }

    pub fn audio_path(&self) -> Option<&Path> {
        self.audio.as_deref()
    }

    pub fn microphone_path(&self) -> Option<&Path> {
        self.microphone.as_deref()
    }
}

impl Drop for MacCapturePipes {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.video);
        if let Some(path) = &self.audio {
            let _ = fs::remove_file(path);
        }
        if let Some(path) = &self.microphone {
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

fn video_writer_loop(
    video_path: PathBuf,
    receiver: Receiver<Vec<u8>>,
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
    let _ = ready.send(Ok(()));

    let frame_interval = Duration::from_secs_f64(1.0 / fps.max(1) as f64);
    let mut next_frame = Instant::now();
    let mut latest_frame: Option<Vec<u8>> = None;
    loop {
        let wait = next_frame.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(wait) {
            Ok(bytes) => latest_frame = Some(bytes),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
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

fn audio_writer_loop(
    audio_path: PathBuf,
    receiver: Receiver<Vec<u8>>,
    stopping: Arc<AtomicBool>,
) -> Result<(), String> {
    let mut audio = open_fifo_writer(&audio_path, &stopping)
        .map_err(|error| format!("Ouverture du flux audio macOS impossible : {error}"))?;
    loop {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(bytes) => {
                if let Err(error) = audio.write_all(&bytes) {
                    if stopping.load(Ordering::Acquire) {
                        break;
                    }
                    return Err(format!("Écriture du flux audio macOS impossible : {error}"));
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if stopping.load(Ordering::Acquire) {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    Ok(())
}

/// Converts CoreAudio's native PCM sample format into a stable f32le stream.
/// This also handles 24-bit and unsigned formats without relying on FFmpeg
/// support for platform-specific packed PCM representations.
fn microphone_samples_to_f32(data: &cpal::Data, sample_format: cpal::SampleFormat) -> Vec<u8> {
    let mut output = Vec::with_capacity(data.len().saturating_mul(4));
    macro_rules! append_as_f32 {
        ($sample_type:ty) => {
            if let Some(samples) = data.as_slice::<$sample_type>() {
                for sample in samples {
                    let normalized: f32 = sample.to_sample::<f32>();
                    output.extend_from_slice(&normalized.to_le_bytes());
                }
            }
        };
    }

    match sample_format {
        cpal::SampleFormat::F32 => append_as_f32!(f32),
        cpal::SampleFormat::F64 => append_as_f32!(f64),
        cpal::SampleFormat::I8 => append_as_f32!(i8),
        cpal::SampleFormat::I16 => append_as_f32!(i16),
        cpal::SampleFormat::I24 => append_as_f32!(cpal::I24),
        cpal::SampleFormat::I32 => append_as_f32!(i32),
        cpal::SampleFormat::I64 => append_as_f32!(i64),
        cpal::SampleFormat::U8 => append_as_f32!(u8),
        cpal::SampleFormat::U16 => append_as_f32!(u16),
        cpal::SampleFormat::U24 => append_as_f32!(cpal::U24),
        cpal::SampleFormat::U32 => append_as_f32!(u32),
        cpal::SampleFormat::U64 => append_as_f32!(u64),
        _ => {}
    }
    output
}

/// Samples the selected CoreAudio input briefly and returns its normalized RMS level.
pub fn microphone_input_level(device_name: &str) -> Result<f32, String> {
    let device = find_input_device(device_name)?;
    let supported = device.default_input_config().map_err(|error| {
        format!("Impossible de lire l'entrée microphone « {device_name} » : {error}")
    })?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let (sender, receiver) = mpsc::sync_channel::<f32>(1);
    let stream = device
        .build_input_stream_raw(
            &config,
            sample_format,
            move |data, _| {
                let bytes = microphone_samples_to_f32(data, sample_format);
                let mut sum = 0.0f64;
                let mut count = 0usize;
                for sample in bytes.chunks_exact(4) {
                    let value = f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]);
                    if value.is_finite() {
                        sum += (value as f64) * (value as f64);
                        count += 1;
                    }
                }
                if count > 0 {
                    let rms = (sum / count as f64).sqrt().clamp(0.0, 1.0) as f32;
                    let _ = sender.try_send(rms);
                }
            },
            |error| eprintln!("Microphone meter callback error: {error}"),
            Some(Duration::from_secs(2)),
        )
        .map_err(|error| format!("Ouverture du microphone impossible : {error}"))?;
    stream
        .play()
        .map_err(|error| format!("Démarrage du microphone impossible : {error}"))?;
    let level = receiver
        .recv_timeout(Duration::from_millis(350))
        .map_err(|_| "Aucun échantillon reçu du microphone (délai dépassé). Vérifiez l'autorisation Microphone de macOS.".to_string())?;
    drop(stream);
    Ok(level)
}

struct MacMicrophoneCapture {
    stream: Option<cpal::Stream>,
    writer: Option<JoinHandle<Result<(), String>>>,
    stopping: Arc<AtomicBool>,
    runtime_error: Arc<Mutex<Option<String>>>,
}

impl MacMicrophoneCapture {
    fn stop(mut self) -> Result<(), String> {
        // Stop the CoreAudio callback before closing the FIFO writer.
        self.stream.take();
        self.stopping.store(true, Ordering::Release);
        let writer_result = match self.writer.take().map(JoinHandle::join) {
            Some(Ok(result)) => result,
            Some(Err(_)) => Err("Le writer du microphone macOS s'est interrompu.".into()),
            None => Ok(()),
        };
        let runtime_error = self
            .runtime_error
            .lock()
            .ok()
            .and_then(|error| error.clone());
        match runtime_error {
            Some(error) => Err(format!("Erreur du microphone macOS : {error}")),
            None => writer_result,
        }
    }
}

impl Drop for MacMicrophoneCapture {
    fn drop(&mut self) {
        self.stream.take();
        self.stopping.store(true, Ordering::Release);
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

fn start_microphone_capture(
    path: PathBuf,
    device_name: &str,
    expected: MicrophoneSpec,
) -> Result<MacMicrophoneCapture, String> {
    let device = find_input_device(device_name)?;
    let supported = device.default_input_config().map_err(|error| {
        format!(
            "Impossible d'ouvrir l'entrée microphone « {device_name} ». Vérifiez l'autorisation Microphone dans Réglages Système > Confidentialité et sécurité. Détail : {error}"
        )
    })?;
    if supported.sample_rate() != expected.sample_rate
        || supported.channels() != expected.channels
        || supported.sample_format() != expected.sample_format
    {
        return Err(format!(
            "Le format de l'entrée microphone « {device_name} » a changé depuis le démarrage. Relancez le Replay."
        ));
    }

    let config: cpal::StreamConfig = supported.into();
    let (sender, receiver) = mpsc::sync_channel::<Vec<u8>>(64);
    let stopping = Arc::new(AtomicBool::new(false));
    let writer_stopping = Arc::clone(&stopping);
    let writer = thread::spawn(move || {
        audio_writer_loop(path, receiver, writer_stopping)
    });
    let runtime_error = Arc::new(Mutex::new(None));
    let callback_error = Arc::clone(&runtime_error);

    let stream = match device.build_input_stream_raw(
        &config,
        expected.sample_format,
        move |data, _| {
            let bytes = microphone_samples_to_f32(data, expected.sample_format);
            if !bytes.is_empty() {
                let _ = sender.try_send(bytes);
            }
        },
        move |error| {
            if let Ok(mut slot) = callback_error.lock() {
                *slot = Some(error.to_string());
            }
        },
        Some(Duration::from_secs(5)),
    ) {
        Ok(stream) => stream,
        Err(error) => {
            stopping.store(true, Ordering::Release);
            let _ = writer.join();
            return Err(format!(
                "Impossible de démarrer le microphone « {device_name} ». Vérifiez l'autorisation Microphone dans Réglages Système > Confidentialité et sécurité. Détail : {error}"
            ));
        }
    };

    if let Err(error) = stream.play() {
        stopping.store(true, Ordering::Release);
        drop(stream);
        let _ = writer.join();
        return Err(format!(
            "Impossible d'activer le microphone « {device_name} ». Vérifiez l'autorisation Microphone dans Réglages Système > Confidentialité et sécurité. Détail : {error}"
        ));
    }

    Ok(MacMicrophoneCapture {
        stream: Some(stream),
        writer: Some(writer),
        stopping,
        runtime_error,
    })
}

struct ScreenCaptureHandler {
    video_sender: SyncSender<Vec<u8>>,
    audio_sender: Option<SyncSender<Vec<u8>>>,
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
                let _ = self.video_sender.try_send(packed);
            }
            SCStreamOutputType::Audio => {
                if let (Some(sender), Some(bytes)) =
                    (self.audio_sender.as_ref(), audio_sample_to_f32_stereo(&sample))
                {
                    let _ = sender.try_send(bytes);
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
        microphone_source: Option<(String, MicrophoneSpec)>,
        child: &mut Child,
    ) -> Result<Self, String> {
        let (stop_tx, stop_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let join = thread::spawn(move || {
            run_capture(
                pipes,
                width,
                height,
                fps,
                include_cursor,
                microphone_source,
                stop_rx,
                ready_tx,
            )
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
    microphone_source: Option<(String, MicrophoneSpec)>,
    stop_rx: Receiver<()>,
    ready_tx: mpsc::Sender<Result<(), String>>,
) -> Result<(), String> {
    let stopping = Arc::new(AtomicBool::new(false));

    // Use independent bounded queues and writer threads for video and audio.
    // FFmpeg may not open its audio FIFO until it has received the first video
    // packets, so waiting for both FIFO opens before starting ScreenCaptureKit
    // would create a circular startup wait.
    let (video_tx, video_rx) = mpsc::sync_channel::<Vec<u8>>(4);
    let (video_ready_tx, video_ready_rx) = mpsc::channel();
    let video_path = pipes.video.clone();
    let video_stopping = Arc::clone(&stopping);
    let video_writer = thread::spawn(move || {
        video_writer_loop(video_path, video_rx, video_stopping, fps, video_ready_tx)
    });

    let (audio_tx, audio_writer) = if let Some(audio_path) = pipes.audio.clone() {
        let (sender, receiver) = mpsc::sync_channel::<Vec<u8>>(64);
        let audio_stopping = Arc::clone(&stopping);
        let writer = thread::spawn(move || {
            audio_writer_loop(audio_path, receiver, audio_stopping)
        });
        (Some(sender), Some(writer))
    } else {
        (None, None)
    };

    match video_ready_rx.recv_timeout(FIFO_OPEN_TIMEOUT + Duration::from_secs(2)) {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            stopping.store(true, Ordering::Release);
            drop(video_tx);
            drop(audio_tx);
            let _ = video_writer.join();
            if let Some(writer) = audio_writer {
                let _ = writer.join();
            }
            let _ = ready_tx.send(Err(error.clone()));
            return Err(error);
        }
        Err(error) => {
            stopping.store(true, Ordering::Release);
            drop(video_tx);
            drop(audio_tx);
            let _ = video_writer.join();
            if let Some(writer) = audio_writer {
                let _ = writer.join();
            }
            let message = format!("Le tube vidéo FFmpeg macOS n'est pas prêt : {error}");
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
            video_sender: video_tx.clone(),
            audio_sender: audio_tx.clone(),
            expected_width: width as usize,
            expected_height: height as usize,
        };
        stream
            .add_output_handler(handler, SCStreamOutputType::Screen)
            .map_err(|error| format!("Activation de la capture vidéo impossible : {error}"))?;
        if pipes.audio.is_some() {
            let handler = ScreenCaptureHandler {
                video_sender: video_tx.clone(),
                audio_sender: audio_tx.clone(),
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

    let stream = match stream_result {
        Ok(stream) => stream,
        Err(error) => {
            stopping.store(true, Ordering::Release);
            drop(video_tx);
            drop(audio_tx);
            let _ = video_writer.join();
            if let Some(writer) = audio_writer {
                let _ = writer.join();
            }
            let _ = ready_tx.send(Err(error.clone()));
            return Err(error);
        }
    };

    // The video FIFO is now flowing. FFmpeg can advance through its audio
    // inputs. The microphone uses its own callback and writer, so it never
    // blocks ScreenCaptureKit's video/system-audio delivery.
    let microphone_capture = if let Some((device_name, spec)) = microphone_source {
        let Some(path) = pipes.microphone_path().map(Path::to_path_buf) else {
            let _ = stream.stop_capture();
            drop(stream);
            stopping.store(true, Ordering::Release);
            drop(video_tx);
            drop(audio_tx);
            let _ = video_writer.join();
            if let Some(writer) = audio_writer {
                let _ = writer.join();
            }
            let error = "Le tube du microphone macOS n'a pas été créé.".to_string();
            let _ = ready_tx.send(Err(error.clone()));
            return Err(error);
        };
        match start_microphone_capture(path, &device_name, spec) {
            Ok(capture) => Some(capture),
            Err(error) => {
                let _ = stream.stop_capture();
                drop(stream);
                stopping.store(true, Ordering::Release);
                drop(video_tx);
                drop(audio_tx);
                let _ = video_writer.join();
                if let Some(writer) = audio_writer {
                    let _ = writer.join();
                }
                let _ = ready_tx.send(Err(error.clone()));
                return Err(error);
            }
        }
    } else {
        None
    };

    let _ = ready_tx.send(Ok(()));
    let _ = stop_rx.recv();
    let stop_result = stream
        .stop_capture()
        .map_err(|error| format!("Arrêt ScreenCaptureKit impossible : {error}"));
    drop(stream);
    let microphone_result = match microphone_capture {
        Some(capture) => capture.stop(),
        None => Ok(()),
    };
    drop(video_tx);
    drop(audio_tx);
    stopping.store(true, Ordering::Release);

    let video_result = match video_writer.join() {
        Ok(result) => result,
        Err(_) => Err("Le writer vidéo ScreenCaptureKit s'est interrompu.".into()),
    };
    let audio_result = match audio_writer {
        Some(writer) => match writer.join() {
            Ok(result) => result,
            Err(_) => Err("Le writer audio ScreenCaptureKit s'est interrompu.".into()),
        },
        None => Ok(()),
    };

    stop_result
        .and(video_result)
        .and(audio_result)
        .and(microphone_result)
}
