//! Process matching by command line / working directory.
//!
//! Some games cannot be identified by their executable path alone:
//! - Minecraft instances all run as `java`/`javaw`, only the instance folder
//!   in their arguments or working directory tells them apart.
//! - Windows games started through Wine/Proton on Linux (Heroic, Legendary)
//!   report the Wine loader as their executable; the game path only shows up
//!   in the command line (often as `Z:\home\...`).

use std::path::Path;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// Normalizes a path for loose comparison across `/` and `\` separators,
/// Wine drive prefixes (`Z:`) and case.
pub fn norm_path(raw: &str) -> String {
    let mut s = raw.trim().trim_matches('"').replace('\\', "/").to_lowercase();
    // Wine maps the host root to Z:, so "z:/home/me/game" == "/home/me/game".
    if s.len() >= 3 && s.starts_with("z:/") {
        s = s[2..].to_string();
    }
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// True if `haystack` (a normalized string) refers to `dir` (normalized)
/// or a path inside it.
fn refers_to_dir(haystack: &str, dir: &str) -> bool {
    if dir.len() < 4 {
        return false;
    }
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(dir) {
        let end = start + pos + dir.len();
        match haystack[end..].chars().next() {
            None | Some('/') | Some('"') | Some(';') | Some(':') => return true,
            _ => {}
        }
        let step = haystack[start + pos..]
            .chars()
            .next()
            .map(char::len_utf8)
            .unwrap_or(1);
        start = start + pos + step;
        if start >= haystack.len() {
            break;
        }
    }
    false
}

pub struct ProcEntry {
    pub pid: u32,
    pub name: String,
    /// Normalized exe path, cwd and every argument.
    pub haystacks: Vec<String>,
}

pub struct ProcSnapshot {
    pub entries: Vec<ProcEntry>,
}

impl ProcSnapshot {
    /// Reads every process with its command line and working directory.
    pub fn capture() -> Self {
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_cwd(UpdateKind::OnlyIfNotSet),
        );
        let own_pid = std::process::id();
        let mut entries = Vec::new();
        for (pid, p) in sys.processes() {
            let pid = pid.as_u32();
            if pid == own_pid {
                continue;
            }
            let mut haystacks = Vec::new();
            if let Some(exe) = p.exe() {
                haystacks.push(norm_path(&exe.to_string_lossy()));
            }
            if let Some(cwd) = p.cwd() {
                haystacks.push(norm_path(&cwd.to_string_lossy()));
            }
            for arg in p.cmd() {
                let a = arg.to_string_lossy();
                if !a.trim().is_empty() {
                    haystacks.push(norm_path(&a));
                }
            }
            entries.push(ProcEntry {
                pid,
                name: p.name().to_string_lossy().to_lowercase(),
                haystacks,
            });
        }
        Self { entries }
    }

    /// PIDs whose exe, cwd or arguments point inside `dir`.
    /// `filter` lets callers restrict to some process names (e.g. java).
    pub fn pids_referencing_dir(&self, dir: &Path, filter: impl Fn(&ProcEntry) -> bool) -> Vec<u32> {
        let target = norm_path(&dir.to_string_lossy());
        self.entries
            .iter()
            .filter(|e| filter(e))
            .filter(|e| e.haystacks.iter().any(|h| refers_to_dir(h, &target)))
            .map(|e| e.pid)
            .collect()
    }
}

pub fn is_java_process(e: &ProcEntry) -> bool {
    matches!(
        e.name.as_str(),
        "java" | "javaw" | "java.exe" | "javaw.exe"
    ) || e.haystacks.first().map(|exe| {
        exe.ends_with("/java") || exe.ends_with("/javaw") || exe.ends_with("/java.exe") || exe.ends_with("/javaw.exe")
    }).unwrap_or(false)
}

/// Ignores launcher front-ends so stopping a game never kills Heroic/Prism itself.
pub fn is_launcher_frontend(e: &ProcEntry) -> bool {
    let n = e.name.as_str();
    n.starts_with("heroic")
        || n == "legendary"
        || n.starts_with("prismlauncher")
        || n == "curseforge.exe"
        || n == "modrinth app.exe"
        || n == "modrinth-app"
        || n == "wineserver"
        || n == "explorer.exe"
        || n == "steam"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn norm_path_handles_wine_and_separators() {
        assert_eq!(norm_path(r"Z:\home\me\Games\Foo\"), "/home/me/games/foo");
        assert_eq!(norm_path("/home/me/Games/Foo/"), "/home/me/games/foo");
        assert_eq!(norm_path(r#""C:\Users\Me\curseforge""#), "c:/users/me/curseforge");
    }

    #[cfg(unix)]
    #[test]
    fn snapshot_finds_process_by_cwd_and_args() {
        let dir = std::env::temp_dir().join(format!("kuro-proc-test-{}", std::process::id()));
        let inner = dir.join("minecraft");
        std::fs::create_dir_all(&inner).unwrap();
        let mut child = std::process::Command::new("sleep")
            .arg("5")
            .current_dir(&inner)
            .spawn()
            .unwrap();
        let snap = ProcSnapshot::capture();
        let found = snap.pids_referencing_dir(&dir, |_| true);
        let other = snap.pids_referencing_dir(&dir.with_extension("other"), |_| true);
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(found.contains(&child.id()), "child not matched by cwd");
        assert!(!other.contains(&child.id()));
    }

    #[test]
    fn refers_to_dir_respects_boundaries() {
        let dir = "/home/me/instances/foo";
        assert!(refers_to_dir("/home/me/instances/foo", dir));
        assert!(refers_to_dir("/home/me/instances/foo/minecraft", dir));
        assert!(refers_to_dir("-djava.library.path=/home/me/instances/foo/natives", dir));
        assert!(!refers_to_dir("/home/me/instances/foo 2/minecraft", dir));
        assert!(!refers_to_dir("/home/me/instances/foobar", dir));
    }
}
