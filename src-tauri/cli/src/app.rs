//! Finding the CompressO app, reaching it (see `cli_server.rs` in the app) & starting it in the
//! background when it is not running.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::error::CliError;

/// The app's identifier (`tauri.conf.json`), the name of its data folder; keep it the same as
/// `IDENTIFIER` in the app's `cli_server.rs` (a test there checks both)
const IDENTIFIER: &str = "com.rccompress.app";

/// Passed to the app when it is started from here: no window, & it quits once done
const BACKGROUND_ARG: &str = "--background";

/// The app's data folder, as the app has it (Tauri's `app_data_dir`)
pub fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join("Library/Application Support")
                .join(IDENTIFIER),
        )
    }
    #[cfg(target_os = "linux")]
    {
        let data_home = std::env::var_os("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
            })?;
        Some(data_home.join(IDENTIFIER))
    }
    #[cfg(windows)]
    {
        let app_data = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(app_data).join(IDENTIFIER))
    }
}

/// The settings the app writes for the command line (see `cli_settings.rs` in the app)
pub fn settings_file() -> Option<PathBuf> {
    data_dir().map(|directory| directory.join("cli-settings.json"))
}

/// Where the app listens (see `socket_path` in `cli_server.rs`)
#[cfg(unix)]
fn socket_path() -> Option<PathBuf> {
    let path = data_dir()?.join("cli.sock");
    if path.as_os_str().len() < 100 {
        return Some(path);
    }
    // SAFETY: `getuid` has no preconditions
    let uid = unsafe { libc::getuid() };
    Some(PathBuf::from(format!("/tmp/compresso-{uid}.sock")))
}

#[cfg(unix)]
pub type Stream = tokio::net::UnixStream;

#[cfg(windows)]
pub type Stream = tokio::net::windows::named_pipe::NamedPipeClient;

/// A connection to the running app, if it is running
#[cfg(unix)]
pub async fn connect() -> Option<Stream> {
    tokio::net::UnixStream::connect(socket_path()?).await.ok()
}

#[cfg(windows)]
pub async fn connect() -> Option<Stream> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let name = format!(r"\\.\pipe\{IDENTIFIER}-{user}");
    tokio::net::windows::named_pipe::ClientOptions::new()
        .open(name)
        .ok()
}

/// A connection to the app, started in the background first when it is not running.
/// `on_starting` is called once when it has to be started.
pub async fn connect_or_start(mut on_starting: impl FnMut()) -> Result<Stream, CliError> {
    if let Some(stream) = connect().await {
        return Ok(stream);
    }
    on_starting();
    start_app()?;
    // Usually a second or two; longer when the computer is busy
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(250)).await;
        if let Some(stream) = connect().await {
            return Ok(stream);
        }
    }
    Err(CliError::app(
        "CompressO was started, but it did not respond. Open CompressO once, then try again.",
    ))
}

/// This program, with symbolic links resolved (e.g. `/usr/local/bin/compresso`)
fn current_exe() -> Option<PathBuf> {
    let path = std::env::current_exe().ok()?;
    Some(std::fs::canonicalize(&path).unwrap_or(path))
}

/// The app's executable next to this program: in the same folder (inside `CompressO.app`, the
/// install folder, `/usr/bin` or the AppImage, or a development build), or one folder up
/// (Windows' `bin`)
fn find_app_executable() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("COMPRESSO_APP") {
        return Some(PathBuf::from(path));
    }
    find_app_near(&current_exe()?)
}

/// The app next to `exe` (this program). Never this program or a copy of it: Windows ignores upper &
/// lower case, so `CompressO.exe` also finds `compresso.exe`, which `bin` has next to
/// `rc-compress.exe`, and a command would start a command instead of the app.
fn find_app_near(exe: &Path) -> Option<PathBuf> {
    let directory = exe.parent()?;
    let names: &[&str] = if cfg!(windows) {
        &["CompressO.exe", "compressO.exe"]
    } else {
        // Linux packages name it after the product, in lower case with a dash
        &["compressO", "CompressO", "compress-o"]
    };
    let found = [Some(directory), directory.parent()]
        .into_iter()
        .flatten()
        .flat_map(|folder| names.iter().map(move |name| folder.join(name)))
        .find(|path| path.is_file() && !is_same_file(path, exe) && has_exact_name(path));
    found
}

/// Whether the file is named exactly so on the disk, upper & lower case included
#[cfg(windows)]
fn has_exact_name(path: &Path) -> bool {
    std::fs::canonicalize(path).is_ok_and(|on_disk| on_disk.file_name() == path.file_name())
}

/// Elsewhere the command (`compresso-cli`) & the app differ by more than upper & lower case
#[cfg(not(windows))]
fn has_exact_name(_path: &Path) -> bool {
    true
}

fn is_same_file(first: &Path, second: &Path) -> bool {
    match (std::fs::canonicalize(first), std::fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => first == second,
    }
}

/// The `.app` bundle an executable is in (`CompressO.app/Contents/MacOS/compressO`)
#[cfg(target_os = "macos")]
fn app_bundle(executable: &Path) -> Option<PathBuf> {
    let macos = executable.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && bundle.extension()? == "app")
        .then(|| bundle.to_path_buf())
}

fn start_app() -> Result<(), CliError> {
    // Linux AppImage: the command line runs inside the image (see `--cli` in the app), which is
    // started again to run the app
    #[cfg(target_os = "linux")]
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return spawn_detached(Path::new(&appimage));
    }
    let executable = find_app_executable().ok_or_else(|| {
        CliError::app("CompressO could not be found. Reinstall CompressO, then try again.")
    })?;
    // Started by the system, so it runs as an app of its own (not of this terminal)
    #[cfg(target_os = "macos")]
    if let Some(bundle) = app_bundle(&executable) {
        let status = std::process::Command::new("/usr/bin/open")
            .arg("-g")
            .arg("-a")
            .arg(&bundle)
            .arg("--args")
            .arg(BACKGROUND_ARG)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map_err(|err| CliError::app(format!("CompressO could not be started: {err}")))?;
        return if status.success() {
            Ok(())
        } else {
            Err(CliError::app("CompressO could not be started."))
        };
    }
    spawn_detached(&executable)
}

/// Starts the app on its own, so it keeps running when this terminal closes
fn spawn_detached(executable: &Path) -> Result<(), CliError> {
    let mut command = std::process::Command::new(executable);
    command
        .arg(BACKGROUND_ARG)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid` is async-signal-safe, as `pre_exec` requires
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        keep_own_output();
    }
    command
        .spawn()
        .map(|_| ())
        .map_err(|err| CliError::app(format!("CompressO could not be started: {err}")))
}

/// Keeps this program's input & output from the app it starts. Windows hands a new process every
/// inheritable handle, also those it doesn't use, so a script or agent reading this program's output
/// would wait until the app quits.
#[cfg(windows)]
fn keep_own_output() {
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };
    for stream in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: only reads which handle this process has for the stream
        stop_inheriting(unsafe { GetStdHandle(stream) });
    }
}

#[cfg(windows)]
fn stop_inheriting(handle: windows_sys::Win32::Foundation::HANDLE) {
    use windows_sys::Win32::Foundation::{SetHandleInformation, HANDLE_FLAG_INHERIT};
    // SAFETY: a missing or invalid handle only makes the call fail, which changes nothing
    unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("compresso-app-{label}-{}", std::process::id()));
            std::fs::create_dir_all(dir.join("bin")).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str) -> PathBuf {
            let path = self.0.join(name);
            std::fs::write(&path, b"x").unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The Windows install: `compressO.exe`, and this program as `bin\compresso.exe`
    #[test]
    fn the_command_in_bin_finds_the_app_and_not_itself() {
        let install = TempDir::new("bin");
        let suffix = std::env::consts::EXE_SUFFIX;
        let app = install.file(&format!("compressO{suffix}"));
        let command = install.file(&format!("bin/compresso{suffix}"));
        let found = find_app_near(&command).expect("the app is found");
        assert!(is_same_file(&found, &app), "found {}", found.display());
    }

    /// The installer puts the command in `bin` under both its names
    #[test]
    fn each_of_the_two_commands_in_bin_finds_the_app() {
        let install = TempDir::new("both");
        let suffix = std::env::consts::EXE_SUFFIX;
        let app = install.file(&format!("compressO{suffix}"));
        let commands = ["compresso", "rc-compress"]
            .map(|name| install.file(&format!("bin/{name}{suffix}")));
        for command in commands {
            let found = find_app_near(&command).expect("the app is found");
            assert!(is_same_file(&found, &app), "{} found {}", command.display(), found.display());
        }
    }

    #[test]
    fn no_app_is_found_when_only_the_command_is_there() {
        let install = TempDir::new("alone");
        let command = install.file(&format!("bin/compresso{}", std::env::consts::EXE_SUFFIX));
        assert_eq!(find_app_near(&command), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_handle_is_no_longer_passed_on() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{
            GetHandleInformation, SetHandleInformation, HANDLE_FLAG_INHERIT,
        };
        let install = TempDir::new("handle");
        let file = std::fs::File::open(install.file("output.txt")).unwrap();
        let handle = file.as_raw_handle();
        let is_inherited = || {
            let mut flags = 0;
            // SAFETY: the file is open until the end of the test
            assert_ne!(unsafe { GetHandleInformation(handle, &mut flags) }, 0);
            flags & HANDLE_FLAG_INHERIT != 0
        };
        // SAFETY: as above
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
        assert!(is_inherited());
        stop_inheriting(handle);
        assert!(!is_inherited());
    }
}
