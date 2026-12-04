//! Auto-save / crash recovery: while a project has unsaved changes, a copy is written every few
//! minutes to `<settings>\recovery\session-<pid>.neramit-recovery`. A clean exit (or Save) deletes
//! it; a copy left behind by a process that is no longer running is offered at the next start.

use crate::model::Project;
use std::path::{Path, PathBuf};

const EXT: &str = "neramit-recovery";
const VERSION: u32 = 1;

/// One auto-saved copy of a project.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RecoveryEntry {
    pub version: u32,
    /// local time, "YYYY-MM-DD HH:MM:SS"
    pub saved_at: String,
    /// the file the project was opened from / saved to (None: never saved)
    #[serde(default)]
    pub original_path: Option<String>,
    /// file name or "Project1", for the recovery list
    #[serde(default)]
    pub title: String,
    pub project: Project,
}

impl RecoveryEntry {
    pub fn new(project: Project, original_path: Option<&Path>, title: String) -> Self {
        RecoveryEntry {
            version: VERSION,
            saved_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            original_path: original_path.map(|p| p.display().to_string()),
            title,
            project,
        }
    }
}

/// What the recovery dialog lists (the project itself is read only when it is recovered).
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryMeta {
    pub file: PathBuf,
    pub saved_at: String,
    pub original_path: Option<String>,
    pub title: String,
    pub tasks: usize,
}

pub fn recovery_dir() -> Option<PathBuf> {
    crate::app::settings_dir().map(|d| d.join("recovery"))
}

fn session_name(pid: u32) -> String {
    format!("session-{pid}.{EXT}")
}

/// This process's recovery file.
pub fn session_file() -> Option<PathBuf> {
    recovery_dir().map(|d| d.join(session_name(std::process::id())))
}

/// Write `entry` to `dest` through a temporary file, so a crash while writing never leaves a
/// half-written copy in place of the previous good one.
pub fn write_atomic(dest: &Path, entry: &RecoveryEntry) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create the recovery folder: {e}"))?;
    }
    let json = serde_json::to_vec(entry).map_err(|e| e.to_string())?;
    let tmp = dest.with_extension(format!("{EXT}.tmp"));
    std::fs::write(&tmp, &json).map_err(|e| format!("Cannot write the recovery file: {e}"))?;
    // std::fs::rename replaces an existing file on Windows too (MoveFileExW REPLACE_EXISTING)
    if let Err(e) = std::fs::rename(&tmp, dest) {
        let _ = std::fs::remove_file(dest);
        std::fs::rename(&tmp, dest).map_err(|_| format!("Cannot write the recovery file: {e}"))?;
    }
    Ok(())
}

pub fn load_entry(path: &Path) -> Result<RecoveryEntry, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read the recovery file: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Invalid recovery file: {e}"))
}

pub fn remove_file(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Last-modified time of a file on disk (for noticing changes made by other programs).
pub fn file_mtime(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn pid_of(name: &str) -> Option<u32> {
    name.strip_prefix("session-")?.strip_suffix(&format!(".{EXT}"))?.parse().ok()
}

/// Is a process with this id still running (another Neramit Planner window)?
#[cfg(windows)]
fn process_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE
    }
}

#[cfg(not(windows))]
fn process_alive(_pid: u32) -> bool {
    false
}

/// Recovery copies in `dir` left by processes that are no longer running, newest first.
pub fn list_orphaned(dir: &Path, current_pid: u32) -> Vec<RecoveryMeta> {
    list_with(dir, current_pid, process_alive)
}

fn list_with(dir: &Path, current_pid: u32, alive: impl Fn(u32) -> bool) -> Vec<RecoveryMeta> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Some(pid) = pid_of(&name) else { continue };
        if pid == current_pid || alive(pid) {
            continue;
        }
        match load_entry(&path) {
            Ok(en) => out.push(RecoveryMeta {
                file: path,
                saved_at: en.saved_at,
                original_path: en.original_path,
                title: en.title,
                tasks: en.project.tasks.len(),
            }),
            // an unreadable copy is of no use: drop it
            Err(_) => remove_file(&path),
        }
    }
    out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neramit-recovery-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn write_list_load_remove_round_trip() {
        let dir = temp_dir("rt");
        let mut p = Project::new();
        p.title = "Bridge".into();
        let mut e = RecoveryEntry::new(p, Some(Path::new("C:\\Plans\\bridge.neramit")), "bridge.neramit".into());
        e.saved_at = "2026-01-02 03:04:05".into();
        let f = dir.join(session_name(999_001));
        write_atomic(&f, &e).unwrap();
        // overwriting keeps one good file and no temporary left over
        write_atomic(&f, &e).unwrap();
        assert!(!f.with_extension(format!("{EXT}.tmp")).exists());
        // this process's own file and live processes are not offered
        std::fs::copy(&f, dir.join(session_name(42))).unwrap();
        std::fs::write(dir.join("other.txt"), b"x").unwrap();
        std::fs::write(dir.join(session_name(7)), b"not json").unwrap();
        let list = list_with(&dir, 999_002, |pid| pid == 42);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].file, f);
        assert_eq!(list[0].title, "bridge.neramit");
        assert_eq!(list[0].saved_at, "2026-01-02 03:04:05");
        // the broken copy was dropped
        assert!(!dir.join(session_name(7)).exists());
        assert!(list_with(&dir, 999_001, |pid| pid == 42).is_empty());
        let back = load_entry(&f).unwrap();
        assert_eq!(back.project.title, "Bridge");
        assert_eq!(back.original_path.as_deref(), Some("C:\\Plans\\bridge.neramit"));
        remove_file(&f);
        assert!(!f.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pid_is_read_from_the_file_name() {
        assert_eq!(pid_of("session-1234.neramit-recovery"), Some(1234));
        assert_eq!(pid_of("session-x.neramit-recovery"), None);
        assert_eq!(pid_of("session-12.neramit"), None);
    }
}
