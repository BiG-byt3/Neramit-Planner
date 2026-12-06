//! Cross-platform OS abstraction layer (Windows / macOS / Linux) to isolate platform-specific
//! directory resolution and process helpers from core scheduling and UI logic.

use std::path::PathBuf;

/// Returns true when compiled for Windows.
pub const fn is_windows() -> bool {
    cfg!(target_os = "windows")
}

/// Returns the current target OS name ("windows", "macos", "linux", etc.).
pub const fn os_name() -> &'static str {
    std::env::consts::OS
}

/// Returns the user's home directory across Windows (`USERPROFILE`) and Unix (`HOME`).
pub fn user_home_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
    }
}

/// Returns the per-user application data directory for Neramit Planner.
pub fn app_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("HOME"))
            .map(|b| PathBuf::from(b).join("Neramit Planner"))
    }
    #[cfg(target_os = "macos")]
    {
        user_home_dir().map(|h| h.join("Library").join("Application Support").join("Neramit Planner"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| user_home_dir().map(|h| h.join(".config")))
            .map(|b| b.join("neramit-planner"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_helpers_return_valid_os_name() {
        assert!(!os_name().is_empty());
        assert_eq!(is_windows(), cfg!(target_os = "windows"));
    }
}
