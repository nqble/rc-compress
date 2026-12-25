//! The brief notice a right-click menu launch shows: a small window in the bottom-right corner of the screen
//! with the progress of its files, then how it went (`src/routes/webviews/menu-notice/`), which closes itself
//! a few seconds later. It never takes the keyboard from the file manager. The queue is compressed meanwhile
//! by the tray window, or the main one, hidden, where there is no tray icon (Linux, or turned off).
//!
//! Windows & macOS can turn it off (Settings -> Right-click Menu): the tray icon shows the progress as well.
//! Linux has no tray icon, so there it is always on.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

/// Must match `MENU_NOTICE_WINDOW_LABEL` in `src/tauri/commands/menuNotice.ts` & `capabilities/menu-notice.json`
pub const MENU_NOTICE_WINDOW_LABEL: &str = "menu-notice";
const MENU_NOTICE_URL: &str = "webviews/menu-notice";

/// Its width in logical pixels, & its height until the page tells its own (see `fit_menu_notice`)
const NOTICE_WIDTH: f64 = 360.0;
const NOTICE_HEIGHT: f64 = 136.0;
/// The tallest a page may ask for
const MAX_NOTICE_HEIGHT: f64 = 400.0;
/// Its distance from the screen's edges, in logical pixels. Linux doesn't tell every panel's size, so it is
/// kept clear of a bottom one there.
#[cfg(target_os = "linux")]
const SCREEN_MARGIN: f64 = 48.0;
#[cfg(not(target_os = "linux"))]
const SCREEN_MARGIN: f64 = 16.0;

const MAIN_WINDOW_LABEL: &str = "main";

/// The setting (Settings -> Right-click Menu), once a window has told it (see `set_menu_notice_enabled`)
static IS_ENABLED: AtomicBool = AtomicBool::new(true);

/// The media that was already done when the notice opened, which it doesn't show
static EARLIER_IDS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Set while the window is being made, on another thread, so launches at once make one window
static IS_OPENING: AtomicBool = AtomicBool::new(false);

/// Set once the page has shown the window (see `fit_menu_notice`): shown before, it is an empty black box
static IS_PAGE_READY: AtomicBool = AtomicBool::new(false);

/// The launches whose files are being read (a large folder takes a while), before they are queued
static READING: AtomicUsize = AtomicUsize::new(0);

/// Keeps the notice open, & so the app it may be the only sign of, until dropped (see `close_menu_notice`)
pub struct ReadingFiles(());

impl ReadingFiles {
    pub fn start() -> Self {
        READING.fetch_add(1, Ordering::SeqCst);
        Self(())
    }
}

impl Drop for ReadingFiles {
    fn drop(&mut self) {
        READING.fetch_sub(1, Ordering::SeqCst);
    }
}

pub fn is_enabled() -> bool {
    cfg!(target_os = "linux") || IS_ENABLED.load(Ordering::SeqCst)
}

/// Opens the notice, or shows it again when it was hidden. Called before the launch's files are queued.
pub fn show(app_handle: &AppHandle) {
    if !is_enabled() {
        return;
    }
    if let Some(window) = app_handle.get_webview_window(MENU_NOTICE_WINDOW_LABEL) {
        if IS_PAGE_READY.load(Ordering::SeqCst) {
            show_without_focus(&window);
        }
        return;
    }
    if IS_OPENING.swap(true, Ordering::SeqCst) {
        return;
    }
    IS_PAGE_READY.store(false, Ordering::SeqCst);
    if let Ok(mut earlier) = EARLIER_IDS.lock() {
        *earlier = crate::tauri_commands::drop_queue::finished_ids(app_handle);
    }
    // On another thread: launches arrive on the main one, where creating a webview deadlocks in Windows
    // (see `create_tray_window_in_background`)
    let app_handle = app_handle.clone();
    std::thread::spawn(move || {
        if let Err(err) = create(&app_handle) {
            log::error!("[menu-notice] Could not show the notice: {}", err);
        }
        IS_OPENING.store(false, Ordering::SeqCst);
    });
}

/// Made hidden; the page shows it once it knows its height (see `fit_menu_notice`)
fn create(app_handle: &AppHandle) -> Result<(), String> {
    let builder = WebviewWindowBuilder::new(
        app_handle,
        MENU_NOTICE_WINDOW_LABEL,
        WebviewUrl::App(MENU_NOTICE_URL.into()),
    )
    .title("rc-compress")
    .decorations(false)
    // Windows 11 & macOS draw it with a shadow, Windows 11 also with rounded corners
    .shadow(true)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .skip_taskbar(true)
    .always_on_top(true)
    // Not to take the keyboard from the file manager the person is using
    .focused(false)
    .visible(false)
    .inner_size(NOTICE_WIDTH, NOTICE_HEIGHT);
    let window = builder.build().map_err(|err| err.to_string())?;
    // WebKitGTK on Linux makes the window taller than asked (200 pixels for 136), and its size is
    // only known once it is shown: placed again then, so its bottom keeps its margin
    // (once per new size: moving the window reports its size again, which must not move it again)
    let placed = window.clone();
    let last_size = Mutex::new(None);
    window.on_window_event(move |event| {
        let tauri::WindowEvent::Resized(size) = event else {
            return;
        };
        let mut last = last_size
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *last == Some(*size) {
            return;
        }
        *last = Some(*size);
        place(&placed, (f64::from(size.width), f64::from(size.height)));
    });
    Ok(())
}

/// Moves the notice to its corner, for a window of `size` (physical pixels)
fn place(window: &WebviewWindow, size: (f64, f64)) {
    let Some(monitor) = window.primary_monitor().ok().flatten() else {
        return;
    };
    // Without the taskbar or the Dock
    let area = monitor.work_area();
    let origin = (area.position.x, area.position.y);
    let screen = (area.size.width, area.size.height);
    let (x, y) = corner_position(origin, screen, size, monitor.scale_factor());
    let _ = window.set_position(PhysicalPosition::new(x - side_border(window), y));
}

/// The invisible border Windows adds at the left of a window with a shadow, in physical pixels (0 elsewhere)
fn side_border(window: &WebviewWindow) -> i32 {
    match (window.outer_size(), window.inner_size()) {
        (Ok(outer), Ok(inner)) => (outer.width.saturating_sub(inner.width) / 2) as i32,
        _ => 0,
    }
}

/// Where the notice's top-left corner goes, in physical pixels, for the free part of the screen (its
/// `origin` & size) and a window of those sizes: SCREEN_MARGIN in from the right and bottom edges
fn corner_position(
    origin: (i32, i32),
    screen: (u32, u32),
    window: (f64, f64),
    scale_factor: f64,
) -> (i32, i32) {
    let margin = SCREEN_MARGIN * scale_factor;
    let right = f64::from(screen.0) - window.0 - margin;
    let bottom = f64::from(screen.1) - window.1 - margin;
    (
        origin.0 + right.max(0.0).round() as i32,
        origin.1 + bottom.max(0.0).round() as i32,
    )
}

/// Shows it with the keyboard left where it is: showing a window the usual way activates it on Windows
#[cfg(windows)]
fn show_without_focus(window: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWNOACTIVATE};

    if let Ok(handle) = window.hwnd() {
        unsafe { ShowWindow(handle.0.cast(), SW_SHOWNOACTIVATE) };
    }
}

#[cfg(not(windows))]
fn show_without_focus(window: &WebviewWindow) {
    let _ = window.show();
}

/// Tauri still counts a window shown by `show_without_focus` as hidden, so its own `hide` does nothing
#[cfg(windows)]
fn hide(window: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};

    if let Ok(handle) = window.hwnd() {
        unsafe { ShowWindow(handle.0.cast(), SW_HIDE) };
    }
}

#[cfg(not(windows))]
fn hide(window: &WebviewWindow) {
    let _ = window.hide();
}

/// The page's height, told each time it changes: the notice is made that tall, & shown the first time
#[tauri::command]
pub async fn fit_menu_notice(window: WebviewWindow, height: f64, show: bool) -> Result<(), String> {
    let height = height.clamp(1.0, MAX_NOTICE_HEIGHT);
    window
        .set_size(LogicalSize::new(NOTICE_WIDTH, height))
        .map_err(|err| err.to_string())?;
    let scale_factor = window.scale_factor().unwrap_or(1.0);
    place(&window, (NOTICE_WIDTH * scale_factor, height * scale_factor));
    if show {
        IS_PAGE_READY.store(true, Ordering::SeqCst);
        show_without_focus(&window);
    }
    Ok(())
}

/// The media the notice doesn't show, as it was done before the notice opened
#[tauri::command]
pub fn menu_notice_earlier_ids() -> Vec<String> {
    EARLIER_IDS.lock().map(|ids| ids.clone()).unwrap_or_default()
}

/// The setting, told by the main window & by the notice itself, which may open before that one has loaded
#[tauri::command]
pub fn set_menu_notice_enabled(app_handle: AppHandle, enabled: bool) {
    IS_ENABLED.store(enabled, Ordering::SeqCst);
    if is_enabled() {
        return;
    }
    if let Some(window) = app_handle.get_webview_window(MENU_NOTICE_WINDOW_LABEL) {
        let _ = window.destroy();
        // It may have opened to say this, before the setting was known
        crate::sys::explorer_menu::show_skipped_note_in_tray(&app_handle);
    }
}

/// Hides the notice while its files are still being compressed; it closes once they are done
#[tauri::command]
pub fn hide_menu_notice(app_handle: AppHandle) {
    if let Some(window) = app_handle.get_webview_window(MENU_NOTICE_WINDOW_LABEL) {
        hide(&window);
    }
}

/// The notice is done (or the person closed it). An app that a menu launch started, with its main window
/// hidden & no tray icon, has nothing left to show, so it quits, as it would once its window is closed.
#[tauri::command]
pub fn close_menu_notice(app_handle: AppHandle) {
    // Another launch's files joined it meanwhile, or are about to
    let is_reading = READING.load(Ordering::SeqCst) > 0;
    if is_reading || crate::tauri_commands::drop_queue::is_quick_compress_active(&app_handle) {
        return;
    }
    if let Some(window) = app_handle.get_webview_window(MENU_NOTICE_WINDOW_LABEL) {
        let _ = window.destroy();
    }
    let is_busy = crate::tauri_commands::drop_queue::is_queue_active(&app_handle);
    if !is_main_window_visible(&app_handle) && !has_tray_icon(&app_handle) && !is_busy {
        log::info!("[menu-notice] Done, and no window is open: quitting");
        app_handle.exit(0);
    }
}

fn is_main_window_visible(app_handle: &AppHandle) -> bool {
    app_handle
        .get_webview_window(MAIN_WINDOW_LABEL)
        .map_or(false, |window| window.is_visible().unwrap_or(false))
}

#[cfg(any(target_os = "macos", windows))]
fn has_tray_icon(app_handle: &AppHandle) -> bool {
    app_handle
        .tray_by_id(crate::tray_popover::TRAY_WINDOW_LABEL)
        .is_some()
}

#[cfg(target_os = "linux")]
fn has_tray_icon(_app_handle: &AppHandle) -> bool {
    false
}

/// "Open App" on the notice: the main window, with the queue, in its place
#[tauri::command]
pub async fn open_main_window_from_notice(app_handle: AppHandle) {
    open_main_window(&app_handle);
    if let Some(notice) = app_handle.get_webview_window(MENU_NOTICE_WINDOW_LABEL) {
        let _ = notice.destroy();
    }
}

/// Shows & focuses the main window, on every system
pub fn open_main_window(app_handle: &AppHandle) {
    // It may have been closed, while the app keeps running in the tray
    #[cfg(any(target_os = "macos", windows))]
    if let Err(err) = crate::tauri_commands::tray::focus_or_create_main_window(app_handle) {
        log::error!("Failed to open the main window: {err}");
    }
    #[cfg(target_os = "linux")]
    if let Some(window) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARGIN: i32 = SCREEN_MARGIN as i32;

    #[test]
    fn it_sits_in_the_bottom_right_corner() {
        assert_eq!(
            corner_position((0, 0), (1920, 1040), (360.0, 136.0), 1.0),
            (1560 - MARGIN, 904 - MARGIN)
        );
        // A HiDPI screen: the same place, in twice the pixels
        assert_eq!(
            corner_position((0, 0), (3840, 2080), (720.0, 272.0), 2.0),
            (3120 - 2 * MARGIN, 1808 - 2 * MARGIN)
        );
    }

    #[test]
    fn a_taskbar_at_the_top_or_the_left_moves_it_along() {
        assert_eq!(
            corner_position((60, 40), (1860, 1040), (360.0, 136.0), 1.0),
            (1560 - MARGIN, 944 - MARGIN)
        );
    }

    #[test]
    fn a_window_taller_than_asked_keeps_its_margin() {
        // WebKitGTK made it 200 pixels tall for 136 (seen on Ubuntu 24.04): its bottom stays as far in
        let (_, top) = corner_position((0, 0), (1600, 1000), (360.0, 200.0), 1.0);
        assert_eq!(top + 200, 1000 - MARGIN);
    }

    #[test]
    fn a_tiny_screen_keeps_it_on_screen() {
        assert_eq!(corner_position((0, 0), (200, 100), (360.0, 136.0), 1.0), (0, 0));
    }
}
