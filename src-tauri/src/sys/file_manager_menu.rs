//! The switch "Show in the file manager's menu" (Settings -> Right-click Menu): adds or removes
//! rc-compress's entries in the file manager's right-click menu, at each start (so they follow the
//! app when it is moved) & when the switch changes. macOS: Finder's Quick Actions (`finder_menu.rs`);
//! Linux: Dolphin, Files & Nemo (`linux_menu.rs`); Windows: the installer adds them
//! (`src-tauri/windows/hooks.nsh`) and the switch isn't shown, so only the name of the user's size is kept up
//! to date (`explorer_fit_size.rs`).
//!
//! `fit_size_in_mb` is the user's size of "Fit to" (the same page), which its entry is named after.

#[tauri::command]
pub async fn set_file_manager_menu_enabled(
    enabled: bool,
    fit_size_in_mb: f64,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || apply(enabled, &size_name(fit_size_in_mb)))
        .await
        .map_err(|err| err.to_string())?
}

#[cfg(target_os = "macos")]
fn apply(enabled: bool, your_size: &str) -> Result<(), String> {
    super::finder_menu::apply(enabled, your_size)
}

#[cfg(target_os = "linux")]
fn apply(enabled: bool, your_size: &str) -> Result<(), String> {
    super::linux_menu::apply(enabled, your_size)
}

#[cfg(windows)]
fn apply(_enabled: bool, your_size: &str) -> Result<(), String> {
    crate::win::explorer_fit_size::set_name(your_size)
}

/// "50 MB", "12.5 MB"
fn size_name(megabytes: f64) -> String {
    format!("{megabytes} MB")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_sizes_have_no_decimals() {
        assert_eq!(size_name(50.0), "50 MB");
        assert_eq!(size_name(12.5), "12.5 MB");
    }
}
