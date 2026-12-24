//! Makes the `compresso` command available in terminals (Settings -> CLI): the command
//! line tool ships next to the app's executable as `compresso-cli` (`compresso` would clash with
//! `compressO` on file systems that ignore case), & is exposed as `compresso`:
//! - macOS: a symbolic link in `/usr/local/bin`, made with the administrator's approval
//! - Windows: a copy in the `bin` folder of the install folder, which is added to the user's PATH
//!   (the installer does the same, see `windows/hooks.nsh`)
//! - Linux: `/usr/bin/compresso` from the .deb package, or for an AppImage a script in
//!   `~/.local/bin` that runs the AppImage's command line (see `--cli` in `main.rs`)
//!
//! rc-compress: the same command is also installed as `rc-compress` (`EXTRA_COMMAND`), next to
//! `compresso` in each of these places; `compresso` stays, as compressO's name.
use std::path::{Path, PathBuf};

use serde::Serialize;

/// rc-compress's own name for the command, installed next to `compresso`. Must match
/// `windows/hooks.nsh` and `linux/postinst.sh` & `linux/prerm.sh`
const EXTRA_COMMAND: &str = "rc-compress";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CliInstallStatus {
    /// `installed`, `notInstalled`, `broken` (pointing to a CompressO that was moved or removed),
    /// or `unavailable` (no command line next to the app, e.g. a development build without it)
    state: &'static str,
    /// Where the command is, or would be, installed
    path: Option<String>,
    /// Whether the app can install & remove it (otherwise its installer does)
    can_install: bool,
}

/// The command line tool next to the app's executable
pub fn bundled_cli() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "compresso-cli.exe"
    } else {
        "compresso-cli"
    };
    let path = exe.parent()?.join(name);
    path.is_file().then_some(path)
}

/// The folder an AppImage was run from, for the file names given to its command line. The AppImage
/// changes to its own folder before the app starts, and leaves the original one in `OWD`
#[cfg(target_os = "linux")]
pub fn appimage_launch_folder() -> Option<PathBuf> {
    launch_folder(std::env::var_os("APPIMAGE"), std::env::var_os("OWD"))
}

/// `original` (`OWD`) counts only inside an AppImage: elsewhere it could be anyone's variable
#[cfg(target_os = "linux")]
fn launch_folder(
    appimage: Option<std::ffi::OsString>,
    original: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    appimage?;
    let folder = PathBuf::from(original?);
    folder.is_dir().then_some(folder)
}

fn install_status(state: &'static str, path: &Path, can_install: bool) -> CliInstallStatus {
    CliInstallStatus {
        state,
        path: Some(path.display().to_string()),
        can_install,
    }
}

fn unavailable() -> CliInstallStatus {
    CliInstallStatus {
        state: "unavailable",
        path: None,
        can_install: false,
    }
}

#[tauri::command]
pub fn get_cli_install_status() -> CliInstallStatus {
    platform::status()
}

#[tauri::command]
pub async fn install_cli() -> Result<CliInstallStatus, String> {
    tauri::async_runtime::spawn_blocking(platform::install)
        .await
        .map_err(|err| err.to_string())??;
    Ok(platform::status())
}

#[tauri::command]
pub async fn uninstall_cli() -> Result<CliInstallStatus, String> {
    tauri::async_runtime::spawn_blocking(platform::uninstall)
        .await
        .map_err(|err| err.to_string())??;
    Ok(platform::status())
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::process::Command;

    const LINK: &str = "/usr/local/bin/compresso";
    const LINK_FOLDER: &str = "/usr/local/bin";

    fn extra_link() -> PathBuf {
        Path::new(LINK_FOLDER).join(EXTRA_COMMAND)
    }

    pub fn status() -> CliInstallStatus {
        let link = Path::new(LINK);
        let Some(cli) = bundled_cli() else {
            return unavailable();
        };
        // Installed before `rc-compress` was added: installing again adds it
        if link.exists() && std::fs::symlink_metadata(extra_link()).is_err() {
            return install_status("broken", link, true);
        }
        let Ok(target) = std::fs::read_link(link) else {
            return install_status(
                if link.exists() {
                    "broken"
                } else {
                    "notInstalled"
                },
                link,
                true,
            );
        };
        let is_ours = std::fs::canonicalize(&target).ok() == std::fs::canonicalize(&cli).ok();
        let state = if is_ours {
            "installed"
        } else if target.exists() {
            // Another copy of CompressO (e.g. in Downloads): installing points it to this one
            "notInstalled"
        } else {
            "broken"
        };
        install_status(state, link, true)
    }

    /// Text in an AppleScript string
    fn applescript_text(text: &str) -> String {
        text.replace('\\', "\\\\").replace('"', "\\\"")
    }

    /// Runs a shell command, asking for the administrator's approval when the folder needs it
    fn run_privileged(script: &str) -> Result<(), String> {
        let direct = Command::new("/bin/sh").arg("-c").arg(script).output();
        if direct.is_ok_and(|output| output.status.success()) {
            return Ok(());
        }
        let apple_script = format!(
            "do shell script \"{}\" with administrator privileges",
            applescript_text(script)
        );
        let output = Command::new("/usr/bin/osascript")
            .arg("-e")
            .arg(apple_script)
            .output()
            .map_err(|err| err.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            // -128: the user cancelled the password prompt
            if error.contains("-128") {
                Err(String::from("CANCELLED"))
            } else {
                Err(error.trim().to_string())
            }
        }
    }

    /// A path quoted for the shell
    fn shell_quote(path: &Path) -> String {
        format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
    }

    pub fn install() -> Result<(), String> {
        let cli = bundled_cli().ok_or("The command line tool is missing from the app")?;
        run_privileged(&format!(
            "mkdir -p {LINK_FOLDER} && ln -sfn {cli} {LINK} && ln -sfn {cli} {extra}",
            cli = shell_quote(&cli),
            extra = shell_quote(&extra_link()),
        ))
    }

    pub fn uninstall() -> Result<(), String> {
        let extra = extra_link();
        if std::fs::symlink_metadata(LINK).is_err() && std::fs::symlink_metadata(&extra).is_err() {
            return Ok(());
        }
        run_privileged(&format!("rm -f {LINK} {}", shell_quote(&extra)))
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    /// `CREATE_NO_WINDOW`: PowerShell runs without a console window
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    /// `rc-compress.exe`, the command's second name (see `EXTRA_COMMAND`)
    fn extra_exe() -> String {
        format!("{EXTRA_COMMAND}.exe")
    }

    /// The `bin` folder of the install folder, added to the PATH
    fn bin_dir() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join("bin"))
    }

    /// The user's PATH, as stored (not this process', which is from when it started)
    fn user_path() -> String {
        Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "[Environment]::GetEnvironmentVariable('Path', 'User')",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .unwrap_or_default()
    }

    fn has_entry(path: &str, folder: &Path) -> bool {
        let folder = folder.display().to_string().to_lowercase();
        path.split(';')
            .any(|entry| entry.trim().trim_end_matches('\\').to_lowercase() == folder)
    }

    /// Sets the user's PATH (PowerShell tells running programs, e.g. Explorer, of the change)
    fn set_user_path(path: &str) -> Result<(), String> {
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "[Environment]::SetEnvironmentVariable('Path', $env:COMPRESSO_PATH, 'User')",
            ])
            .env("COMPRESSO_PATH", path)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|err| err.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    pub fn status() -> CliInstallStatus {
        let (Some(_), Some(bin)) = (bundled_cli(), bin_dir()) else {
            return unavailable();
        };
        let command = bin.join("compresso.exe");
        let has_commands = command.is_file() && bin.join(extra_exe()).is_file();
        let state = match (has_commands, has_entry(&user_path(), &bin)) {
            (true, true) => "installed",
            (false, false) => "notInstalled",
            _ => "broken",
        };
        install_status(state, &command, true)
    }

    pub fn install() -> Result<(), String> {
        let cli = bundled_cli().ok_or("The command line tool is missing from the app")?;
        let bin = bin_dir().ok_or("The install folder could not be found")?;
        std::fs::create_dir_all(&bin).map_err(|err| err.to_string())?;
        std::fs::copy(&cli, bin.join("compresso.exe")).map_err(|err| err.to_string())?;
        std::fs::copy(&cli, bin.join(extra_exe())).map_err(|err| err.to_string())?;
        let path = user_path();
        if !has_entry(&path, &bin) {
            let entry = bin.display().to_string();
            let path = if path.is_empty() {
                entry
            } else {
                format!("{};{entry}", path.trim_end_matches(';'))
            };
            set_user_path(&path)?;
        }
        Ok(())
    }

    pub fn uninstall() -> Result<(), String> {
        let bin = bin_dir().ok_or("The install folder could not be found")?;
        let path = user_path();
        if has_entry(&path, &bin) {
            let folder = bin.display().to_string().to_lowercase();
            let kept: Vec<&str> = path
                .split(';')
                .filter(|entry| {
                    !entry.trim().is_empty()
                        && entry.trim().trim_end_matches('\\').to_lowercase() != folder
                })
                .collect();
            set_user_path(&kept.join(";"))?;
        }
        let _ = std::fs::remove_file(bin.join("compresso.exe"));
        let _ = std::fs::remove_file(bin.join(extra_exe()));
        let _ = std::fs::remove_dir(&bin);
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    /// The .deb package's command (see `postinst` in `tauri.linux.conf.json`)
    const PACKAGE_COMMAND: &str = "/usr/bin/compresso";

    /// The AppImage this runs from, if any
    fn appimage() -> Option<PathBuf> {
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    }

    /// `~/.local/bin/compresso`, for an AppImage
    fn script_path() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/bin/compresso"))
    }

    /// `~/.local/bin/rc-compress`, the same script under the command's second name
    fn extra_script_path() -> Option<PathBuf> {
        Some(script_path()?.with_file_name(EXTRA_COMMAND))
    }

    fn script(appimage: &Path) -> String {
        let quoted = appimage.display().to_string().replace('\'', "'\\''");
        format!("#!/bin/sh\n# The command line of CompressO (Settings > CLI)\nexec '{quoted}' --cli \"$@\"\n")
    }

    pub fn status() -> CliInstallStatus {
        if bundled_cli().is_none() {
            return unavailable();
        }
        let Some(appimage) = appimage() else {
            // Installed by the package
            let command = Path::new(PACKAGE_COMMAND);
            return install_status(
                if command.exists() {
                    "installed"
                } else {
                    "notInstalled"
                },
                command,
                false,
            );
        };
        let Some(path) = script_path() else {
            return unavailable();
        };
        let extra = extra_script_path().and_then(|extra| std::fs::read_to_string(extra).ok());
        let state = match std::fs::read_to_string(&path) {
            Ok(text) if text == script(&appimage) && extra.as_deref() == Some(text.as_str()) => {
                "installed"
            }
            Ok(_) => "broken",
            Err(_) => "notInstalled",
        };
        install_status(state, &path, true)
    }

    pub fn install() -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let appimage = appimage().ok_or("Only the AppImage can install the command")?;
        let path = script_path().ok_or("The home folder could not be found")?;
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory).map_err(|err| err.to_string())?;
        }
        let extra = extra_script_path().ok_or("The home folder could not be found")?;
        for command in [&path, &extra] {
            std::fs::write(command, script(&appimage)).map_err(|err| err.to_string())?;
            std::fs::set_permissions(command, std::fs::Permissions::from_mode(0o755))
                .map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    pub fn uninstall() -> Result<(), String> {
        let path = script_path().ok_or("The home folder could not be found")?;
        let extra = extra_script_path().ok_or("The home folder could not be found")?;
        for command in [&path, &extra] {
            if let Err(err) = std::fs::remove_file(command) {
                // Already gone is fine
                if err.kind() != std::io::ErrorKind::NotFound {
                    return Err(err.to_string());
                }
            }
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn an_appimage_command_line_runs_in_the_folder_it_was_called_from() {
        let folder = std::env::temp_dir();
        let appimage = Some("/home/me/rc-compress.AppImage".into());
        assert_eq!(
            launch_folder(appimage.clone(), Some(folder.clone().into())),
            Some(folder.clone())
        );
        // Not an AppImage, or no such folder: the current folder stays
        assert_eq!(launch_folder(None, Some(folder.into())), None);
        assert_eq!(launch_folder(appimage.clone(), None), None);
        assert_eq!(
            launch_folder(appimage, Some("/no/such/folder".into())),
            None
        );
    }
}
