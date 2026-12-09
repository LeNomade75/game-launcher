//! On-disk thumbnail cache for cover/icon art. Library grids showed hundreds of full-size
//! (600x900) covers at ~200px, which made WebKit decode far more pixels than it paints.
//! Thumbnails are generated lazily on one background thread; until one exists the original
//! path is returned, and `thumbs-updated` tells the UI to refresh once a batch is done.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use tauri::{AppHandle, Emitter, Manager};

pub const COVER_WIDTH: u32 = 360;
pub const ICON_WIDTH: u32 = 460;

struct Queue {
    pending: Vec<(PathBuf, u32)>,
    queued: HashSet<PathBuf>,
    worker_running: bool,
}

static QUEUE: OnceLock<Mutex<Queue>> = OnceLock::new();

fn queue() -> &'static Mutex<Queue> {
    QUEUE.get_or_init(|| {
        Mutex::new(Queue {
            pending: Vec::new(),
            queued: HashSet::new(),
            worker_running: false,
        })
    })
}

fn cache_dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_cache_dir().ok()?.join("thumbs");
    fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn is_remote_or_inline(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("data:")
}

/// Cache file for `src` at `width`; changes when the source file does.
fn thumb_path(dir: &Path, src: &Path, width: u32) -> Option<PathBuf> {
    let meta = fs::metadata(src).ok()?;
    let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let mut h = DefaultHasher::new();
    src.hash(&mut h);
    (mtime, meta.len(), width).hash(&mut h);
    let ext = if src.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("png")) == Some(true) {
        "png"
    } else {
        "jpg"
    };
    Some(dir.join(format!("{:016x}.{ext}", h.finish())))
}

fn generate(src: &Path, dst: &Path, width: u32) -> Result<(), String> {
    let (w, _) = image::image_dimensions(src).map_err(|e| e.to_string())?;
    if w <= width {
        // Already small: reuse the original by copying so the cache lookup stays uniform
        fs::copy(src, dst).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let img = image::open(src).map_err(|e| e.to_string())?;
    let thumb = img.thumbnail(width, u32::MAX);
    let tmp = dst.with_extension("tmp");
    if dst.extension().and_then(|e| e.to_str()) == Some("png") {
        thumb
            .save_with_format(&tmp, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
    } else {
        let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
            .encode_image(&thumb.to_rgb8())
            .map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp, dst).map_err(|e| e.to_string())
}

fn run_worker(app: AppHandle) {
    let Some(dir) = cache_dir(&app) else {
        return;
    };
    let mut made = 0usize;
    loop {
        let job = {
            let mut q = queue().lock().unwrap_or_else(|e| e.into_inner());
            match q.pending.pop() {
                Some(j) => {
                    q.queued.remove(&j.0);
                    Some(j)
                }
                None => {
                    q.worker_running = false;
                    None
                }
            }
        };
        let Some((src, width)) = job else {
            break;
        };
        if let Some(dst) = thumb_path(&dir, &src, width) {
            if !dst.exists() && generate(&src, &dst, width).is_ok() {
                made += 1;
            }
        }
    }
    if made > 0 {
        let _ = app.emit("thumbs-updated", made);
    }
}

/// The cached thumbnail for a local image, or the original path while it is still being made.
pub fn cached_or_queue(app: &AppHandle, path: &str, width: u32) -> String {
    if path.is_empty() || is_remote_or_inline(path) {
        return path.to_string();
    }
    let src = PathBuf::from(path);
    let Some(dir) = cache_dir(app) else {
        return path.to_string();
    };
    if src.starts_with(&dir) || !src.is_file() {
        return path.to_string();
    }
    let Some(dst) = thumb_path(&dir, &src, width) else {
        return path.to_string();
    };
    if dst.exists() {
        return dst.to_string_lossy().to_string();
    }

    let mut q = queue().lock().unwrap_or_else(|e| e.into_inner());
    if q.queued.insert(src.clone()) {
        q.pending.push((src, width));
    }
    if !q.worker_running {
        q.worker_running = true;
        let handle = app.clone();
        std::thread::spawn(move || run_worker(handle));
    }
    path.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_downscales_and_keeps_small_images() {
        let root = std::env::temp_dir().join(format!("game_launcher_thumb_test_{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let big = root.join("big.png");
        image::RgbImage::from_pixel(600, 900, image::Rgb([200, 40, 40])).save(&big).unwrap();
        let out = root.join("out.png");
        generate(&big, &out, 360).unwrap();
        let (w, h) = image::image_dimensions(&out).unwrap();
        assert_eq!((w, h), (360, 540));

        let small = root.join("small.png");
        image::RgbImage::from_pixel(100, 100, image::Rgb([1, 2, 3])).save(&small).unwrap();
        let out2 = root.join("out2.png");
        generate(&small, &out2, 360).unwrap();
        assert_eq!(image::image_dimensions(&out2).unwrap(), (100, 100));
        let _ = fs::remove_dir_all(&root);
    }
}
