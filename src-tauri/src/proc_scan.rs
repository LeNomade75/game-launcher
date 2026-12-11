//! Snapshot des processus pour identifier les jeux Java par leur dossier d'instance.

use std::path::Path;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

fn norm_path(raw: &str) -> String {
    raw.trim().trim_matches('"').replace('\\', "/").to_lowercase()
}

fn refers_to_dir(haystack: &str, dir: &str) -> bool {
    if dir.len() < 4 { return false; }
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(dir) {
        let end = start + pos + dir.len();
        match haystack[end..].chars().next() {
            None | Some('/') | Some('"') | Some(';') | Some(':') => return true,
            _ => {}
        }
        let step = haystack[start + pos..].chars().next().map(char::len_utf8).unwrap_or(1);
        start += pos + step;
        if start >= haystack.len() { break; }
    }
    false
}

pub struct ProcEntry {
    pub pid: u32,
    pub name: String,
    pub haystacks: Vec<String>,
}

pub struct ProcSnapshot { pub entries: Vec<ProcEntry> }

impl ProcSnapshot {
    pub fn capture() -> Self {
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_exe(UpdateKind::Always)
                .with_cmd(UpdateKind::Always)
                .with_cwd(UpdateKind::Always),
        );
        let own_pid = std::process::id();
        let mut entries = Vec::new();
        for (pid, process) in sys.processes() {
            let pid = pid.as_u32();
            if pid == own_pid { continue; }
            let mut haystacks = Vec::new();
            if let Some(exe) = process.exe() { haystacks.push(norm_path(&exe.to_string_lossy())); }
            if let Some(cwd) = process.cwd() { haystacks.push(norm_path(&cwd.to_string_lossy())); }
            for arg in process.cmd() {
                let value = arg.to_string_lossy();
                if !value.trim().is_empty() { haystacks.push(norm_path(&value)); }
            }
            entries.push(ProcEntry {
                pid,
                name: process.name().to_string_lossy().to_lowercase(),
                haystacks,
            });
        }
        Self { entries }
    }

    pub fn pids_referencing_dir(&self, dir: &Path, filter: impl Fn(&ProcEntry) -> bool) -> Vec<u32> {
        let target = norm_path(&dir.to_string_lossy());
        self.entries.iter()
            .filter(|entry| filter(entry))
            .filter(|entry| entry.haystacks.iter().any(|value| refers_to_dir(value, &target)))
            .map(|entry| entry.pid)
            .collect()
    }
}

pub fn is_java_process(entry: &ProcEntry) -> bool {
    matches!(entry.name.as_str(), "java" | "javaw" | "java.exe" | "javaw.exe")
        || entry.haystacks.first().map(|exe| {
            exe.ends_with("/java") || exe.ends_with("/javaw") || exe.ends_with("/java.exe") || exe.ends_with("/javaw.exe")
        }).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_respects_directory_boundaries() {
        let dir = "/Users/me/Prism/instances/Pack";
        assert!(refers_to_dir("/users/me/prism/instances/pack/.minecraft", &dir.to_lowercase()));
        assert!(refers_to_dir("-djava.library.path=/users/me/prism/instances/pack/natives", &dir.to_lowercase()));
        assert!(!refers_to_dir("/users/me/prism/instances/pack-copy/.minecraft", &dir.to_lowercase()));
    }
}
