#[cfg(any(target_os = "macos", windows))]
pub mod clipboard_watch;
pub mod explorer_menu;
pub mod cli_install;
pub mod cli_ops;
pub mod cli_server;
pub mod cli_settings;
pub mod compressible;
pub mod early_launches;
// The Quick Actions' files are made & tested on every system, written on macOS
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub mod finder_menu;
pub mod file_manager_menu;
pub mod fit_size_setting;
pub mod fs;
pub mod history;
pub mod keep_awake;
// The launch wait's names and wait are tested on every system, used on Windows
#[cfg_attr(not(windows), allow(dead_code))]
pub mod launch_wait;
#[cfg(target_os = "linux")]
pub mod linux_clipboard;
// The entries are made & tested on every system, written on Linux
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod linux_menu;
// Shown on Linux only (no tray icon); its position is tested on every system
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub mod menu_notice;
pub mod logging;
pub mod native_text;
pub mod output_registry;
pub mod presets_bridge;
pub mod quit;
pub mod watch_folders;
pub mod watch_folders_bridge;
pub mod window_bridge;
