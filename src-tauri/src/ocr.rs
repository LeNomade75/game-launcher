use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(target_os = "windows")]
use windows::core::HSTRING;
#[cfg(target_os = "windows")]
use windows::Graphics::Imaging::BitmapDecoder;
#[cfg(target_os = "windows")]
use windows::Media::Ocr::OcrEngine;
#[cfg(target_os = "windows")]
use windows::Storage::{FileAccessMode, StorageFile};

static FRAME_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "windows")]
fn strip_verbatim_prefix(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
}

#[cfg(target_os = "windows")]
pub fn ocr_image_file(path: &Path) -> Option<String> {
    let canon = fs::canonicalize(path).ok()?;
    let clean_path = strip_verbatim_prefix(&canon);

    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(clean_path))
        .ok()?
        .get()
        .ok()?;
    let stream = file.OpenAsync(FileAccessMode::Read).ok()?.get().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
    let bitmap = decoder.GetSoftwareBitmapAsync().ok()?.get().ok()?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
    let text = result.Text().ok()?.to_string();
    let trimmed = text.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// OCR through the `tesseract` CLI (install the matching language packs, e.g. tesseract-data-eng).
#[cfg(not(target_os = "windows"))]
pub fn ocr_image_file(path: &Path) -> Option<String> {
    let out = Command::new("tesseract")
        .arg(path)
        .arg("stdout")
        .args(["--psm", "6"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// One recognised word and its box, in image pixels.
#[derive(Debug, Clone)]
pub struct OcrWord {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub h: f32,
}

#[cfg(target_os = "windows")]
pub fn ocr_image_words(path: &Path) -> Vec<OcrWord> {
    let run = || -> Option<Vec<OcrWord>> {
        let canon = fs::canonicalize(path).ok()?;
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(strip_verbatim_prefix(&canon)))
            .ok()?
            .get()
            .ok()?;
        let stream = file.OpenAsync(FileAccessMode::Read).ok()?.get().ok()?;
        let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
        let bitmap = decoder.GetSoftwareBitmapAsync().ok()?.get().ok()?;
        let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
        let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
        let lines = result.Lines().ok()?;
        let mut out = Vec::new();
        for i in 0..lines.Size().ok()? {
            let words = lines.GetAt(i).ok()?.Words().ok()?;
            for j in 0..words.Size().ok()? {
                let word = words.GetAt(j).ok()?;
                let rect = word.BoundingRect().ok()?;
                out.push(OcrWord {
                    text: word.Text().ok()?.to_string(),
                    x: rect.X,
                    y: rect.Y,
                    h: rect.Height,
                });
            }
        }
        Some(out)
    };
    run().unwrap_or_default()
}

/// Word boxes through `tesseract … tsv`.
#[cfg(not(target_os = "windows"))]
pub fn ocr_image_words(path: &Path) -> Vec<OcrWord> {
    let Ok(out) = Command::new("tesseract")
        .arg(path)
        .arg("stdout")
        .args(["--psm", "11", "tsv"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .skip(1)
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            let text = c.get(11)?.trim();
            if text.is_empty() {
                return None;
            }
            Some(OcrWord {
                text: text.to_string(),
                x: c.get(6)?.parse().ok()?,
                y: c.get(7)?.parse().ok()?,
                h: c.get(9)?.parse().ok()?,
            })
        })
        .collect()
}

/// Frames pulled from one replay segment for OCR.
pub struct ScanFrames {
    /// Center HUD zone (highlight banners such as ACE, CLUTCH, POTG).
    pub hud: Vec<PathBuf>,
    /// VALORANT kill feed, two contrast variants per frame.
    pub feed: Vec<Vec<PathBuf>>,
}

/// White text only (bright and unsaturated), turned black on white: the kill
/// feed draws white names on red or teal plates, which flip OCR polarity.
fn white_text_filter(threshold: u32) -> String {
    format!(
        "format=yuv444p,geq=lum='if(gt(lum(X,Y),{threshold})*lt(abs(cb(X,Y)-128),26)*lt(abs(cr(X,Y)-128),26),0,255)':cb=128:cr=128,format=gray"
    )
}

/// Decodes only the keyframes of a segment (one per second with Kuro's GOP),
/// which is far cheaper than decoding every frame, and crops them for OCR.
pub fn extract_scan_frames(ts_path: &Path, out_dir: &Path, game_name: &str, kill_feed: bool) -> ScanFrames {
    let _ = fs::create_dir_all(out_dir);
    let seq = FRAME_SEQ.fetch_add(1, Ordering::Relaxed);
    let game_lower = game_name.to_ascii_lowercase();
    let hud_crop = if game_lower.contains("overwatch") {
        "crop=iw*0.72:ih*0.76:iw*0.14:ih*0.12,eq=contrast=1.45:brightness=0.05"
    } else if game_lower.contains("valorant") {
        "crop=iw*0.70:ih*0.52:iw*0.15:ih*0.06,eq=contrast=1.45:brightness=0.05"
    } else {
        "crop=iw*0.74:ih*0.66:iw*0.13:ih*0.12,eq=contrast=1.45:brightness=0.05"
    };
    // Top-right kill feed. Thresholded at native size (cheap), then upscaled x3:
    // names are small and OCR misses short ones like "Me".
    let feed_crop = "crop=iw*0.32:ih*0.24:iw*0.68:ih*0.07";
    let upscale = "scale=iw*3:ih*3:flags=lanczos";

    let hud_pattern = out_dir.join(format!("hud_{seq}_%d.png"));
    let feed_a = out_dir.join(format!("feedA_{seq}_%d.png"));
    let feed_b = out_dir.join(format!("feedB_{seq}_%d.png"));

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-y", "-hide_banner", "-loglevel", "error", "-threads", "2", "-skip_frame", "nokey", "-i"])
        .arg(ts_path);
    if kill_feed {
        let graph = format!(
            "[0:v]split=3[a][b][c];[a]{hud_crop}[hud];[b]{feed_crop},{},{upscale}[fa];[c]{feed_crop},{},{upscale}[fb]",
            white_text_filter(170),
            white_text_filter(190)
        );
        cmd.args(["-filter_complex", &graph]);
        for (label, pattern) in [("[hud]", &hud_pattern), ("[fa]", &feed_a), ("[fb]", &feed_b)] {
            cmd.args(["-map", label, "-fps_mode", "passthrough", "-frames:v", "4"]).arg(pattern);
        }
    } else {
        cmd.args(["-vf", hud_crop, "-fps_mode", "passthrough", "-frames:v", "3"]).arg(&hud_pattern);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    crate::platform::no_window(&mut cmd);
    if !matches!(cmd.status(), Ok(s) if s.success()) {
        return ScanFrames { hud: Vec::new(), feed: Vec::new() };
    }

    let numbered = |pattern: &str| -> Vec<PathBuf> {
        (1..=4)
            .map(|i| out_dir.join(pattern.replace("%d", &i.to_string())))
            .filter(|p| p.exists())
            .collect()
    };
    let hud = numbered(&format!("hud_{seq}_%d.png"));
    let a = numbered(&format!("feedA_{seq}_%d.png"));
    let b = numbered(&format!("feedB_{seq}_%d.png"));
    let feed = a
        .into_iter()
        .enumerate()
        .map(|(i, pa)| std::iter::once(pa).chain(b.get(i).cloned()).collect())
        .collect();
    ScanFrames { hud, feed }
}

fn normalize_for_match(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let lower = match ch {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'à' | 'á' | 'â' | 'ã' | 'ä' => 'a',
            'Ç' | 'ç' => 'c',
            'È' | 'É' | 'Ê' | 'Ë' | 'è' | 'é' | 'ê' | 'ë' => 'e',
            'Ì' | 'Í' | 'Î' | 'Ï' | 'ì' | 'í' | 'î' | 'ï' => 'i',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'ù' | 'ú' | 'û' | 'ü' => 'u',
            '’' | '‘' => '\'',
            other => other.to_ascii_lowercase(),
        };
        out.push(lower);
    }
    out
}

/// Checks word boundaries around `needle` inside `haystack` so short tokens like
/// "ace" never match "interface", "espace", "place", or "surface".
fn has_whole_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut offset = 0;
    while let Some(pos) = haystack[offset..].find(needle) {
        let start = offset + pos;
        let end = start + needle.len();
        let left_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
        let right_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        offset = start + 1;
        while offset < bytes.len() && !haystack.is_char_boundary(offset) {
            offset += 1;
        }
    }
    false
}

/// Rejects menus, buy phases, scoreboards, and death screens that cause OCR spam.
fn is_false_positive_context(norm: &str) -> bool {
    const REJECT_PHRASES: &[&str] = &[
        "elimine par",
        "eliminated by",
        "killed by",
        "tue par",
        "vous avez ete elimine",
        "you were eliminated",
        "achat en cours",
        "buy phase",
        "parametres",
        "settings",
        "boutique",
        "carriere",
        "passe de combat",
        "battle pass",
        "tableau des scores",
        "scoreboard",
        "eliminations:",
        "eliminations :",
    ];
    REJECT_PHRASES.iter().any(|p| norm.contains(p))
}

pub fn match_highlight_keyword(game_name: &str, ocr_text: &str) -> Option<String> {
    let norm = normalize_for_match(ocr_text);
    if is_false_positive_context(&norm) {
        return None;
    }

    let game_lower = game_name.to_ascii_lowercase();

    let rules: &[(&str, &str)] = if game_lower.contains("overwatch") {
        // Strict highlight banners only (never generic single-kill/menu "éliminé")
        &[
            ("action de la partie", "POTG"),
            ("play of the game", "POTG"),
            ("elimination d'equipe", "Team Kill"),
            ("team kill", "Team Kill"),
            ("quintuple", "Quintuple Kill"),
            ("quadruple", "Quadruple Kill"),
            ("triple frag", "Triple Kill"),
            ("triple elimination", "Triple Kill"),
            ("triple kill", "Triple Kill"),
            ("double frag", "Double Kill"),
            ("double elimination", "Double Kill"),
            ("double kill", "Double Kill"),
        ]
    } else if game_lower.contains("valorant") {
        &[
            ("flawless", "Flawless"),
            ("impeccable", "Impeccable"),
            ("thrifty", "Thrifty"),
            ("econome", "Économe"),
            ("quadra", "Quadra Kill"),
            ("triple", "Triple Kill"),
            ("clutch", "Clutch"),
            ("ace", "ACE"),
        ]
    } else if game_lower.contains("apex") {
        &[
            ("escouade eliminee", "Squad Wiped"),
            ("squad wiped", "Squad Wiped"),
            ("leader de frags", "Kill Leader"),
            ("kill leader", "Kill Leader"),
            ("champion", "Champion"),
        ]
    } else if game_lower.contains("league of legends") {
        &[
            ("pentakill", "Pentakill"),
            ("penta kill", "Pentakill"),
            ("quadra kill", "Quadra Kill"),
            ("quadruple", "Quadruple"),
            ("triple kill", "Triple Kill"),
            ("double kill", "Double Kill"),
            ("extermination", "ACE"),
            ("ace", "ACE"),
        ]
    } else if game_lower.contains("rocket league") {
        &[
            ("arret epique", "Arrêt Épique"),
            ("epic save", "Epic Save"),
            ("hat trick", "Hat Trick"),
            ("but !", "But"),
            ("goal!", "Goal"),
            ("aerien", "Aérien"),
            ("aerial", "Aerial"),
        ]
    } else if game_lower.contains("fortnite") {
        &[
            ("victoire royale", "Victoire Royale"),
            ("victory royale", "Victory Royale"),
        ]
    } else {
        &[
            ("action de la partie", "POTG"),
            ("play of the game", "POTG"),
            ("victoire royale", "Victoire Royale"),
            ("victory royale", "Victory Royale"),
            ("pentakill", "Pentakill"),
            ("penta kill", "Pentakill"),
            ("quadra kill", "Quadra Kill"),
            ("triple kill", "Triple Kill"),
            ("team kill", "Team Kill"),
            ("clutch", "Clutch"),
            ("ace", "ACE"),
            ("great enemy felled", "Boss Vaincu"),
            ("legend felled", "Boss Vaincu"),
            ("demigod felled", "Boss Vaincu"),
            ("ennemi majeur abattu", "Boss Vaincu"),
            ("legende abattue", "Boss Vaincu"),
        ]
    };

    for (needle, label) in rules {
        // Punctuated banners ("but !", "goal!") or single/multi-word phrases
        let matched = if needle.ends_with('!') {
            norm.contains(needle)
        } else {
            has_whole_phrase(&norm, needle)
        };
        if matched {
            return Some((*label).to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_match_highlight_keywords_multigame() {
        assert_eq!(
            match_highlight_keyword("Overwatch 2", "ACTION DE LA PARTIE · TRIPLE ÉLIMINATION"),
            Some("POTG".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Overwatch 2", "QUADRUPLE FRAG!"),
            Some("Quadruple Kill".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Valorant", "MANCHE IMPECCABLE"),
            Some("Impeccable".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Valorant", "CLUTCH"),
            Some("Clutch".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Valorant", "ACE !"),
            Some("ACE".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Apex Legends", "ESCOUADE ÉLIMINÉE"),
            Some("Squad Wiped".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Rocket League", "ARRÊT ÉPIQUE"),
            Some("Arrêt Épique".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Fortnite", "VICTOIRE ROYALE"),
            Some("Victoire Royale".to_string())
        );
        assert_eq!(
            match_highlight_keyword("Elden Ring", "GREAT ENEMY FELLED"),
            Some("Boss Vaincu".to_string())
        );
    }

    #[test]
    fn test_rejects_false_positives_and_deaths() {
        // "ace" substring inside words must NEVER trigger
        assert_eq!(match_highlight_keyword("Valorant", "interface utilisateur"), None);
        assert_eq!(match_highlight_keyword("Valorant", "espace libre · surface"), None);
        assert_eq!(match_highlight_keyword("Valorant", "Place du marchand"), None);
        // Death screens and scoreboards must NEVER trigger
        assert_eq!(match_highlight_keyword("Overwatch 2", "ÉLIMINÉ PAR GENJI"), None);
        assert_eq!(match_highlight_keyword("Overwatch 2", "Eliminated by Widowmaker"), None);
        assert_eq!(match_highlight_keyword("Overwatch 2", "Éliminations: 12 · Triple kill"), None);
        // Buy phase / menus must NEVER trigger
        assert_eq!(match_highlight_keyword("Valorant", "Achat en cours 0:18 · ACE"), None);
        assert_eq!(match_highlight_keyword("Overwatch 2", "Éliminé Hanzo"), None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_winrt_ocr_engine_initializes() {
        let engine = OcrEngine::TryCreateFromUserProfileLanguages();
        assert!(engine.is_ok());
    }
}
