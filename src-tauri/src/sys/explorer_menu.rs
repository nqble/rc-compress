//! The file manager's right-click menu: its entries launch the app with an action option and the
//! chosen files, e.g. `rc-compress.exe --quick-compress "C:\video.mp4"`.
//! - Windows: the installer adds the entries (`src-tauri/windows/hooks.nsh`) and its uninstaller
//!   removes them. Explorer starts the app once per chosen file; when the app is already running,
//!   each launch reaches it as a second instance (see `on_second_instance` in `main.rs`).
//! - macOS: a launch with arguments runs the command line (see `run_cli_if_asked` in `main.rs`),
//!   which hands the action to the app through its socket (the `menu` request in `cli_server.rs`).
//! - Linux: the entries `linux_menu.rs` writes launch the app as on Windows.
//!
//! On each, a brief notice shows the progress & the result (`menu_notice.rs`).
//!
//! "Open in app…" is a plain launch with the file ("Open with"), & "Other size…" opens a setting
//! (`fit_size_setting.rs`), so only the other actions are handled here.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::compressible::{is_compressible, is_source_code};
use crate::core::domain::CollectedFile;

/// Compress the files with the Quick Compress presets (Settings -> Right-click menu), in the
/// background queue, without opening the main window. Must match `hooks.nsh`.
pub const QUICK_COMPRESS_ARG: &str = "--quick-compress";

/// "Make smaller by N%": `--compress-by=30` makes each file 30% smaller (a target size), with the Quick
/// Compress presets' other settings. Must match `hooks.nsh`.
pub const COMPRESS_BY_ARG: &str = "--compress-by=";

/// The percentages the menu offers; must match `hooks.nsh` and `src/utils/compressBy.ts`
/// (`scripts/test-compress-by.mjs` checks all three)
pub const COMPRESS_BY_PERCENTS: [u8; 9] = [10, 20, 30, 40, 50, 60, 70, 80, 90];

/// "Fit to": `--fit-to=20` compresses each file to fit within 20 MB; `--fit-to=custom` within the
/// size set in the app (Settings -> Right-click Menu). Must match `hooks.nsh`.
pub const FIT_TO_ARG: &str = "--fit-to=";

/// The sizes the menu offers, in MB; must match `hooks.nsh` and `src/utils/compressBy.ts`
pub const FIT_SIZES_IN_MB: [u16; 2] = [20, 25];

/// The sizes earlier versions offered (Discord's limits then), which commands written for them still pass
const EARLIER_FIT_SIZES_IN_MB: [u16; 2] = [8, 10];

/// "Remove metadata": copies each file without its metadata (location, camera, dates), not
/// compressed. Must match `hooks.nsh`.
pub const REMOVE_METADATA_ARG: &str = "--remove-metadata";

/// What a launch from the right-click menu asks for
#[derive(Debug, PartialEq, Eq)]
pub enum MenuAction {
    QuickCompress,
    /// Smaller by this percentage
    CompressBy(u8),
    /// Within this many MB, or (`None`) the size set in the app
    FitTo(Option<u16>),
    RemoveMetadata,
}

/// The right-click menu action a launch asks for, if any (its files are the other arguments)
pub fn action_from_launch_args(args: &[String]) -> Option<MenuAction> {
    for arg in args.iter().skip(1) {
        if arg == QUICK_COMPRESS_ARG {
            return Some(MenuAction::QuickCompress);
        }
        if arg == REMOVE_METADATA_ARG {
            return Some(MenuAction::RemoveMetadata);
        }
        if let Some(percent) = compress_by_percent(arg) {
            return Some(MenuAction::CompressBy(percent));
        }
        if let Some(size) = fit_size(arg) {
            return Some(MenuAction::FitTo(size));
        }
    }
    None
}

/// Whether this app was started by the right-click menu (not already running): its main window then
/// stays hidden, as the file is compressed in the background (see `take_background_launch`)
pub fn is_menu_launch() -> bool {
    let args: Vec<String> = std::env::args().collect();
    action_from_launch_args(&args).is_some()
}

/// The percentage of a `--compress-by=N` option, when N is one the menu offers
fn compress_by_percent(arg: &str) -> Option<u8> {
    let percent = arg.strip_prefix(COMPRESS_BY_ARG)?.parse::<u8>().ok()?;
    COMPRESS_BY_PERCENTS.contains(&percent).then_some(percent)
}

/// The size of a `--fit-to=` option: one the menu offers (`Some(Some(MB))`) or `custom` (`Some(None)`)
fn fit_size(arg: &str) -> Option<Option<u16>> {
    let value = arg.strip_prefix(FIT_TO_ARG)?;
    if value == "custom" {
        return Some(None);
    }
    let megabytes = value.parse::<u16>().ok()?;
    let is_offered = FIT_SIZES_IN_MB.contains(&megabytes);
    let was_offered = EARLIER_FIT_SIZES_IN_MB.contains(&megabytes);
    (is_offered || was_offered).then_some(Some(megabytes))
}

/// Sent to the notice (or the tray window) when none of the files a menu launch chose can be compressed (see `take_skipped_note`)
pub const NOTHING_TO_COMPRESS_EVENT: &str = "nothing-to-compress";

/// How many files the last menu launches chose that could not be compressed, until the notice says so
/// (it may load after the launch, so it asks with `take_skipped_note` as well as listening)
static SKIPPED_FOR_NOTE: AtomicUsize = AtomicUsize::new(0);

/// When a menu launch last queued a file. Explorer starts one launch per selected file, so a `.txt` launch can't see
/// the `.mp4` chosen with it: the note waits `NOTE_GRACE` and is shown only if no launch near it queued anything.
static LAST_QUEUED: Mutex<Option<Instant>> = Mutex::new(None);

/// Explorer's launches for one selection arrive within a fraction of a second (Master measured 0.2 s for 10)
const NOTE_GRACE: Duration = Duration::from_millis(1500);

/// The files a launch chose (folders already opened into their files) that can be compressed, and how many can't
fn split_compressible(files: Vec<CollectedFile>) -> (Vec<CollectedFile>, usize) {
    let (compressible, skipped): (Vec<_>, Vec<_>) =
        files
        .into_iter()
        .partition(|file| is_compressible(&file.path) && !is_source_code(&file.path));
    (compressible, skipped.len())
}

/// Whether the note for files skipped at `skipped_at` is due, checked `grace` later: not when a launch of the same
/// selection queued a file (at most `grace` before it, or any time since)
fn is_note_due(last_queued: Option<Instant>, skipped_at: Instant, grace: Duration) -> bool {
    match last_queued {
        None => true,
        Some(queued_at) => queued_at + grace < skipped_at,
    }
}

/// What the queue needs to know about a menu action
pub fn menu_choice(action: MenuAction) -> crate::tauri_commands::drop_queue::MenuChoice {
    use crate::tauri_commands::drop_queue::MenuChoice;

    match action {
        MenuAction::QuickCompress => MenuChoice::default(),
        MenuAction::CompressBy(percent) => MenuChoice {
            target_percent: Some(percent),
            ..MenuChoice::default()
        },
        MenuAction::RemoveMetadata => MenuChoice {
            remove_metadata: true,
            ..MenuChoice::default()
        },
        MenuAction::FitTo(megabytes) => MenuChoice {
            fit_to_mb: megabytes,
            fit_to_custom: megabytes.is_none(),
            ..MenuChoice::default()
        },
    }
}

/// The action, as the log names it: every action used to log as "Quick Compress", so a "Make smaller by"
/// right after one read as the same files queued twice
fn action_label(menu: &crate::tauri_commands::drop_queue::MenuChoice) -> String {
    if menu.remove_metadata {
        return "Remove metadata".to_string();
    }
    if let Some(percent) = menu.target_percent {
        return format!("Make smaller by {percent}%");
    }
    if let Some(megabytes) = menu.fit_to_mb {
        return format!("Fit to {megabytes} MB");
    }
    if menu.fit_to_custom {
        return "Fit to your size".to_string();
    }
    "Quick Compress".to_string()
}

/// Queues the files of a "Quick Compress", "Make smaller by N%", "Fit to" or "Remove metadata" launch (`menu`).
/// A chosen folder gives the media inside it, subfolders included (each copy is saved next to its original). Files
/// rc-compress cannot compress (a `.txt`, a `.zip`) are skipped; when that is all of them, the notice says so.
pub fn quick_compress(
    app_handle: &tauri::AppHandle,
    paths: Vec<String>,
    menu: crate::tauri_commands::drop_queue::MenuChoice,
) {
    log::info!("[explorer-menu] {} of {} files or folders", action_label(&menu), paths.len());
    // Before the files are queued, as the notice shows the media added from now on
    let _reading = crate::sys::menu_notice::ReadingFiles::start();
    crate::sys::menu_notice::show(app_handle);
    // Also allows the app to read them (asset scopes), as for dropped files & folders
    let (files, unreadable) =
        crate::tauri_commands::fs::allow_readable_asset_scopes(app_handle, paths);
    let (compressible, skipped) = split_compressible(files);
    let skipped = skipped + unreadable;
    if compressible.is_empty() {
        // An empty folder counts as one, so the notice says why nothing happens
        note_skipped_files(app_handle, skipped.max(1));
        return;
    }
    if let Ok(mut last_queued) = LAST_QUEUED.lock() {
        *last_queued = Some(Instant::now());
    }
    crate::tauri_commands::drop_queue::add_files_to_quick_compress_queue(
        app_handle,
        compressible,
        menu,
    );
}

/// Counts the skipped files and, after `NOTE_GRACE`, has the notice say so unless the selection queued a file
fn note_skipped_files(app_handle: &tauri::AppHandle, count: usize) {
    log::info!("[explorer-menu] None of the {count} files can be compressed");
    SKIPPED_FOR_NOTE.fetch_add(count, Ordering::SeqCst);
    let skipped_at = Instant::now();
    let app_handle = app_handle.clone();
    std::thread::spawn(move || {
        std::thread::sleep(NOTE_GRACE);
        let last_queued = LAST_QUEUED.lock().ok().and_then(|last_queued| *last_queued);
        if !is_note_due(last_queued, skipped_at, NOTE_GRACE) {
            SKIPPED_FOR_NOTE.store(0, Ordering::SeqCst);
            return;
        }
        show_skipped_note(&app_handle);
    });
}

/// Says so in the notice (see `menu_notice.rs`), or in the tray's panel when the notice is turned off
fn show_skipped_note(app_handle: &tauri::AppHandle) {
    use tauri::Emitter;

    if crate::sys::menu_notice::is_enabled() {
        crate::sys::menu_notice::show(app_handle);
        let _ = app_handle.emit_to(
            crate::sys::menu_notice::MENU_NOTICE_WINDOW_LABEL,
            NOTHING_TO_COMPRESS_EVENT,
            (),
        );
        return;
    }
    show_skipped_note_in_tray(app_handle);
}

#[cfg(any(target_os = "macos", windows))]
pub fn show_skipped_note_in_tray(app_handle: &tauri::AppHandle) {
    use tauri::Emitter;

    crate::tray_popover::ensure_tray_window(app_handle);
    let _ = app_handle.emit_to(
        crate::tray_popover::TRAY_WINDOW_LABEL,
        NOTHING_TO_COMPRESS_EVENT,
        (),
    );
}

/// Linux has no tray, & its notice is always on
#[cfg(target_os = "linux")]
pub fn show_skipped_note_in_tray(_app_handle: &tauri::AppHandle) {}

/// The files the notice (or the tray window) has a note to show for (0 for none), cleared as it is taken
#[tauri::command]
pub fn take_skipped_note() -> usize {
    SKIPPED_FOR_NOTE.swap(0, Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    fn file(path: &str) -> CollectedFile {
        CollectedFile { path: path.to_string(), relative_dir: String::new() }
    }

    #[test]
    fn the_log_names_each_action() {
        let label = |action| action_label(&menu_choice(action));
        assert_eq!(label(MenuAction::QuickCompress), "Quick Compress");
        assert_eq!(label(MenuAction::CompressBy(50)), "Make smaller by 50%");
        assert_eq!(label(MenuAction::FitTo(Some(8))), "Fit to 8 MB");
        assert_eq!(label(MenuAction::FitTo(None)), "Fit to your size");
        assert_eq!(label(MenuAction::RemoveMetadata), "Remove metadata");
    }

    #[test]
    fn only_media_and_pdfs_are_queued_and_the_rest_counted() {
        let files = vec![file("Trip/clip.mp4"), file("Trip/notes.txt"), file("Trip/Day1/a.jpg"), file("b.zip")];
        let (compressible, skipped) = split_compressible(files);
        let paths: Vec<_> = compressible.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["Trip/clip.mp4", "Trip/Day1/a.jpg"]);
        assert_eq!(skipped, 2);
    }

    #[test]
    fn nothing_compressible_in_an_empty_choice() {
        let (compressible, skipped) = split_compressible(Vec::new());
        assert!(compressible.is_empty());
        assert_eq!(skipped, 0);
    }

    #[test]
    fn no_note_when_the_same_selection_queued_a_file() {
        let grace = Duration::from_millis(1500);
        let skipped_at = Instant::now();
        assert!(is_note_due(None, skipped_at, grace));
        // A video chosen with the .txt, queued just before or just after it
        assert!(!is_note_due(Some(skipped_at - Duration::from_millis(300)), skipped_at, grace));
        assert!(!is_note_due(Some(skipped_at + Duration::from_millis(300)), skipped_at, grace));
        // A file queued long before, by another selection
        assert!(is_note_due(Some(skipped_at - Duration::from_secs(60)), skipped_at, grace));
    }

    #[test]
    fn the_note_is_taken_once() {
        SKIPPED_FOR_NOTE.store(2, Ordering::SeqCst);
        assert_eq!(take_skipped_note(), 2);
        assert_eq!(take_skipped_note(), 0);
    }

    #[test]
    fn quick_compress_is_found_before_or_after_the_file() {
        for launch in [
            args(&["rc-compress.exe", QUICK_COMPRESS_ARG, "C:\\a.mp4"]),
            args(&["rc-compress.exe", "C:\\a.mp4", QUICK_COMPRESS_ARG]),
        ] {
            assert_eq!(
                action_from_launch_args(&launch),
                Some(MenuAction::QuickCompress)
            );
        }
    }

    #[test]
    fn compress_by_reads_the_offered_percentages_only() {
        let launch = args(&["rc-compress.exe", "--compress-by=30", "C:\\a.mp4"]);
        assert_eq!(action_from_launch_args(&launch), Some(MenuAction::CompressBy(30)));
        for unknown in ["--compress-by=35", "--compress-by=0", "--compress-by=100", "--compress-by=x"] {
            let launch = args(&["rc-compress.exe", unknown, "C:\\a.mp4"]);
            assert_eq!(action_from_launch_args(&launch), None, "{unknown}");
        }
    }

    #[test]
    fn fit_to_reads_the_offered_sizes_and_custom_only() {
        // 8 and 10 MB are no longer in the menu, but commands written for earlier versions pass them
        for size in [20, 25, 8, 10] {
            let launch = args(&["rc-compress.exe", &format!("--fit-to={size}"), "C:\\a.mp4"]);
            assert_eq!(action_from_launch_args(&launch), Some(MenuAction::FitTo(Some(size))));
        }
        let launch = args(&["rc-compress.exe", "--fit-to=custom", "C:\\a.mp4"]);
        assert_eq!(action_from_launch_args(&launch), Some(MenuAction::FitTo(None)));
        for unknown in ["--fit-to=9", "--fit-to=", "--fit-to=Custom"] {
            let launch = args(&["rc-compress.exe", unknown, "C:\\a.mp4"]);
            assert_eq!(action_from_launch_args(&launch), None, "{unknown}");
        }
    }

    #[test]
    fn remove_metadata_is_read() {
        let launch = args(&["rc-compress.exe", REMOVE_METADATA_ARG, "C:\\a.jpg"]);
        assert_eq!(action_from_launch_args(&launch), Some(MenuAction::RemoveMetadata));
    }

    #[test]
    fn a_plain_launch_or_open_with_has_no_action() {
        assert_eq!(action_from_launch_args(&args(&["rc-compress.exe"])), None);
        assert_eq!(
            action_from_launch_args(&args(&["rc-compress.exe", "C:\\a.mp4"])),
            None
        );
    }

    #[test]
    fn the_program_path_is_never_read_as_an_action() {
        assert_eq!(
            action_from_launch_args(&args(&[QUICK_COMPRESS_ARG, "C:\\a.mp4"])),
            None
        );
    }
}
