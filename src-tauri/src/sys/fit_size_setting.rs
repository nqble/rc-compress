//! "Fit to > Other size…" in the file manager's right-click menu: opens the app at the setting that holds the
//! user's size (Settings -> Right-click Menu). The chosen files are left as they are: the size is then in the menu.
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter};

/// Must match `hooks.nsh` & MENU_ACTIONS in the command line (`cli/src/args.rs`)
pub const CHANGE_FIT_SIZE_ARG: &str = "--change-fit-size";

/// Must match `CHANGE_FIT_SIZE_EVENT` in `src/tauri/commands/fitSizeSetting.ts`
const CHANGE_FIT_SIZE_EVENT: &str = "change-fit-size";

/// Asked for, until the main window has opened the setting (it may load after the launch, so it asks with
/// `take_fit_size_request` as well as listening)
static IS_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Whether a launch asks for the setting
pub fn is_asked(args: &[String]) -> bool {
    args.iter().skip(1).any(|arg| arg == CHANGE_FIT_SIZE_ARG)
}

/// Has the main window open the setting; showing the window is up to the caller
pub fn request(app_handle: &AppHandle) {
    IS_REQUESTED.store(true, Ordering::SeqCst);
    let _ = app_handle.emit(CHANGE_FIT_SIZE_EVENT, ());
}

/// Whether the setting was asked for, true once for each request
#[tauri::command]
pub fn take_fit_size_request() -> bool {
    IS_REQUESTED.swap(false, Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn only_its_own_option_asks_for_it() {
        assert!(is_asked(&args(&["app.exe", CHANGE_FIT_SIZE_ARG, "C:\\a.mp4"])));
        assert!(!is_asked(&args(&["app.exe", "--fit-to=custom", "C:\\a.mp4"])));
        assert!(!is_asked(&args(&["app.exe"])));
    }

    #[test]
    fn a_request_is_taken_once() {
        IS_REQUESTED.store(true, Ordering::SeqCst);
        assert!(take_fit_size_request());
        assert!(!take_fit_size_request());
    }
}
