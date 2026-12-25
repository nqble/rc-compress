//! rc-compress in the Linux file managers' right-click menus. Each entry runs the app with a menu
//! option & the chosen files (`rc-compress --compress-by=30 <files>`); a launch while the app runs
//! reaches it as a second instance, as on Windows (see `explorer_menu.rs` & `on_second_instance`).
//! The `.deb` and the AppImage can't write into a user's home folder, so the app writes the entries
//! when Settings -> Right-click Menu's switch is on & deletes them when it is turned off:
//! - Dolphin (KDE): a service menu, the whole menu in a "rc-compress" submenu (one level only)
//! - Files (GNOME, Nautilus): scripts in `Scripts > rc-compress`, folders giving the submenus
//! - Nemo (Cinnamon): four actions, as it has no submenus
//!
//! Thunar (Xfce) keeps its custom actions in one file shared with the user's own, so it isn't
//! written to. macOS: `finder_menu.rs`; Windows: the installer (`src-tauri/windows/hooks.nsh`).
use std::path::{Path, PathBuf};

use super::explorer_menu::{
    COMPRESS_BY_ARG, COMPRESS_BY_PERCENTS, FIT_SIZES_IN_MB, FIT_TO_ARG, QUICK_COMPRESS_ARG,
    REMOVE_METADATA_ARG,
};
use super::fit_size_setting::CHANGE_FIT_SIZE_ARG;

/// Where each file manager reads its entries, relative to the user's data folder
/// (`~/.local/share`)
const KDE_SERVICE_MENU: &str = "kio/servicemenus/rc-compress.desktop";
const NAUTILUS_SCRIPTS: &str = "nautilus/scripts/rc-compress";
const NEMO_ACTIONS: &str = "nemo/actions";

/// Nemo's four items: the ones the Windows menu's submenus would hide
const NEMO_COMPRESS_BY_PERCENT: u8 = 50;
const NEMO_FIT_SIZE_IN_MB: u16 = 20;

/// One item of the menu: its name & the option it launches the app with
struct MenuItem {
    title: String,
    option: String,
}

fn item(title: impl Into<String>, option: impl Into<String>) -> MenuItem {
    MenuItem {
        title: title.into(),
        option: option.into(),
    }
}

fn compress_by(percent: u8) -> String {
    format!("{COMPRESS_BY_ARG}{percent}")
}

fn fit_to(size: &str) -> String {
    format!("{FIT_TO_ARG}{size}")
}

/// The sizes of "Fit to", with their names as on Windows (`hooks.nsh`); `your_size` is the one set in
/// the app, e.g. "50 MB"
fn fit_sizes(your_size: &str) -> Vec<MenuItem> {
    let mut sizes: Vec<MenuItem> = FIT_SIZES_IN_MB
        .iter()
        .map(|megabytes| {
            let purpose = if *megabytes < 25 { "Discord" } else { "email" };
            item(
                format!("{megabytes} MB ({purpose})"),
                fit_to(&megabytes.to_string()),
            )
        })
        .collect();
    sizes.push(item(your_size, fit_to("custom")));
    sizes
}

/// A file of the entries, relative to the user's data folder
pub struct EntryFile {
    pub path: PathBuf,
    pub contents: String,
    /// KDE & Nautilus run only entries that are executable
    pub is_executable: bool,
}

/// Every file of the entries, for the app at `executable`; `your_size` names the size set in the app
pub fn entry_files(executable: &Path, your_size: &str) -> Vec<EntryFile> {
    let executable = executable.display().to_string();
    let mut files = vec![kde_service_menu(&executable, your_size)];
    files.extend(nautilus_scripts(&executable, your_size));
    files.extend(nemo_actions(&executable));
    files
}

/// What the switch deletes, relative to the user's data folder: rc-compress's own entries only
pub fn entry_paths() -> Vec<PathBuf> {
    let mut paths = vec![
        PathBuf::from(KDE_SERVICE_MENU),
        PathBuf::from(NAUTILUS_SCRIPTS),
    ];
    paths.extend(nemo_actions("").into_iter().map(|file| file.path));
    paths
}

/// A word for the shell (and Nemo's `Exec`), in single quotes
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// A program path in a `.desktop` file's `Exec`: in double quotes, with `"`, `` ` ``, `$` & `\`
/// escaped, then every `\` escaped again, as the Desktop Entry specification asks
fn desktop_quote(text: &str) -> String {
    let mut quoted = String::new();
    for character in text.chars() {
        if matches!(character, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    format!("\"{}\"", quoted.replace('\\', r"\\"))
}

fn kde_service_menu(executable: &str, your_size: &str) -> EntryFile {
    let mut items = vec![item("Quick Compress", QUICK_COMPRESS_ARG)];
    for percent in COMPRESS_BY_PERCENTS {
        items.push(item(
            format!("Make smaller by {percent}%"),
            compress_by(percent),
        ));
    }
    for size in fit_sizes(your_size) {
        items.push(item(format!("Fit to {}", size.title), size.option));
    }
    items.push(item("Fit to other size…", CHANGE_FIT_SIZE_ARG));
    items.push(item("Remove metadata", REMOVE_METADATA_ARG));

    // Dolphin orders a submenu's actions by id as text, so a zero keeps item02 before item10
    let ids: Vec<String> = (1..=items.len())
        .map(|number| format!("item{number:02}"))
        .collect();
    let mut contents = format!(
        "[Desktop Entry]\nType=Service\nMimeType=all/all;\nActions={};\nX-KDE-Submenu=rc-compress\n",
        ids.join(";")
    );
    let program = desktop_quote(executable);
    for (id, item) in ids.iter().zip(&items) {
        contents.push_str(&format!(
            "\n[Desktop Action {id}]\nName={}\nExec={program} {} %F\n",
            item.title, item.option
        ));
    }
    EntryFile {
        path: PathBuf::from(KDE_SERVICE_MENU),
        contents,
        is_executable: true,
    }
}

/// Turns the script's bare file names into full paths. Nautilus runs a script in the files' folder
/// and passes their names alone, while the AppImage changes to its own folder before the app starts,
/// so the app could not find them by name
const NAUTILUS_FULL_PATHS: &str = "for file do\n  shift\n  case \"$file\" in\n    /*) set -- \"$@\" \"$file\" ;;\n    *) set -- \"$@\" \"$PWD/$file\" ;;\n  esac\ndone\n";

/// A script Nautilus runs with the chosen files as its arguments
fn nautilus_script(path: PathBuf, executable: &str, option: &str) -> EntryFile {
    EntryFile {
        path: Path::new(NAUTILUS_SCRIPTS).join(path),
        contents: format!(
            "#!/bin/sh\n{NAUTILUS_FULL_PATHS}exec {} {option} \"$@\"\n",
            shell_quote(executable)
        ),
        is_executable: true,
    }
}

/// Nautilus shows a script's file name as it is, in name order (numbers by value), so the names carry no ordering number; the top level is in alphabetical order. A name with
/// `%` is left out of the menu altogether, so "Make smaller by" says "percent".
fn nautilus_scripts(executable: &str, your_size: &str) -> Vec<EntryFile> {
    let mut scripts = vec![nautilus_script(
        "Quick Compress".into(),
        executable,
        QUICK_COMPRESS_ARG,
    )];
    for percent in COMPRESS_BY_PERCENTS {
        let path = Path::new("Make smaller by").join(format!("{percent} percent"));
        scripts.push(nautilus_script(path, executable, &compress_by(percent)));
    }
    let other_size = item("Other size…", CHANGE_FIT_SIZE_ARG);
    for size in fit_sizes(your_size).into_iter().chain([other_size]) {
        let path = Path::new("Fit to").join(size.title);
        scripts.push(nautilus_script(path, executable, &size.option));
    }
    scripts.push(nautilus_script(
        "Remove metadata".into(),
        executable,
        REMOVE_METADATA_ARG,
    ));
    scripts
}

fn nemo_actions(executable: &str) -> Vec<EntryFile> {
    let items = [
        (
            "quick",
            item("Quick Compress (rc-compress)", QUICK_COMPRESS_ARG),
        ),
        (
            "compress-by",
            item(
                format!("Make {NEMO_COMPRESS_BY_PERCENT}% smaller (rc-compress)"),
                compress_by(NEMO_COMPRESS_BY_PERCENT),
            ),
        ),
        (
            "fit-to",
            item(
                format!("Fit to {NEMO_FIT_SIZE_IN_MB} MB (rc-compress)"),
                fit_to(&NEMO_FIT_SIZE_IN_MB.to_string()),
            ),
        ),
        (
            "metadata",
            item("Remove metadata (rc-compress)", REMOVE_METADATA_ARG),
        ),
    ];
    let program = shell_quote(executable);
    items
        .into_iter()
        .map(|(id, item)| EntryFile {
            path: Path::new(NEMO_ACTIONS).join(format!("rc-compress-{id}.nemo_action")),
            contents: format!(
                "[Nemo Action]\nName={}\nExec={program} {} %F\nSelection=notnone\nExtensions=any;\n",
                item.title, item.option
            ),
            is_executable: false,
        })
        .collect()
}

/// The executable the entries run: an AppImage's own file, not the folder it is mounted at while
/// it runs (gone once it quits)
fn launched_executable() -> Result<PathBuf, String> {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(appimage));
    }
    std::env::current_exe().map_err(|err| err.to_string())
}

/// The user's data folder (`$XDG_DATA_HOME`, or `~/.local/share`)
fn data_folder() -> Result<PathBuf, String> {
    if let Some(folder) = std::env::var_os("XDG_DATA_HOME").filter(|folder| !folder.is_empty()) {
        return Ok(PathBuf::from(folder));
    }
    let home = std::env::var_os("HOME").ok_or("No home folder")?;
    Ok(PathBuf::from(home).join(".local/share"))
}

/// Adds (`true`) or removes the entries; `your_size` names the size set in the app
pub fn apply(enabled: bool, your_size: &str) -> Result<(), String> {
    let folder = data_folder()?;
    if enabled {
        write_entries(&folder, &entry_files(&launched_executable()?, your_size))
    } else {
        remove_entries(&folder)
    }
}

/// Writes the files that are missing or out of date
fn write_entries(folder: &Path, files: &[EntryFile]) -> Result<(), String> {
    remove_old_nautilus_scripts(folder, files)?;
    for file in files {
        let path = folder.join(&file.path);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(file.contents.as_str()) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        std::fs::write(&path, &file.contents).map_err(|err| err.to_string())?;
        if file.is_executable {
            make_executable(&path)?;
        }
        log::info!("[linux-menu] Wrote {}", file.path.display());
    }
    Ok(())
}

/// Read & run for everyone, written by the user only (`rwxr-xr-x`)
const EXECUTABLE_MODE: u32 = 0o755;

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let permissions = std::fs::Permissions::from_mode(EXECUTABLE_MODE);
    std::fs::set_permissions(path, permissions).map_err(|err| err.to_string())
}

/// The entries are only written on Linux; their tests also run on Windows, which has no such mode
#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<(), String> {
    let _ = EXECUTABLE_MODE;
    Ok(())
}

/// The Nautilus scripts folder is rc-compress's own: when it holds a script the menu no longer has
/// (one an earlier version wrote, under an older name), the folder is cleared so it can't show twice
fn remove_old_nautilus_scripts(folder: &Path, files: &[EntryFile]) -> Result<(), String> {
    let scripts = folder.join(NAUTILUS_SCRIPTS);
    let expected: std::collections::HashSet<PathBuf> =
        files.iter().map(|file| folder.join(&file.path)).collect();
    let mut found = Vec::new();
    collect_files(&scripts, &mut found);
    if found.iter().all(|path| expected.contains(path)) {
        return Ok(());
    }
    std::fs::remove_dir_all(&scripts).map_err(|err| err.to_string())?;
    log::info!("[linux-menu] Removed old {NAUTILUS_SCRIPTS}");
    Ok(())
}

/// Every file under `folder`, at any depth (none when it doesn't exist)
fn collect_files(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, found);
        } else {
            found.push(path);
        }
    }
}

fn remove_entries(folder: &Path) -> Result<(), String> {
    for entry in entry_paths() {
        let path = folder.join(&entry);
        let result = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else if path.exists() {
            std::fs::remove_file(&path)
        } else {
            continue;
        };
        result.map_err(|err| err.to_string())?;
        log::info!("[linux-menu] Removed {}", entry.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXECUTABLE: &str = "/usr/bin/compressO";
    const YOUR_SIZE: &str = "50 MB";

    fn contents_of(files: &[EntryFile], path: &str) -> String {
        files
            .iter()
            .find(|file| file.path == Path::new(path))
            .map(|file| file.contents.clone())
            .unwrap_or_else(|| panic!("no {path}"))
    }

    #[test]
    fn kde_gets_the_whole_menu_in_one_submenu() {
        let menu = contents_of(&entry_files(Path::new(EXECUTABLE), YOUR_SIZE), KDE_SERVICE_MENU);
        assert!(menu.contains("X-KDE-Submenu=rc-compress"));
        assert!(menu.contains("Exec=\"/usr/bin/compressO\" --quick-compress %F"));
        for percent in COMPRESS_BY_PERCENTS {
            assert!(
                menu.contains(&format!("--compress-by={percent} %F")),
                "{percent}%"
            );
        }
        for megabytes in FIT_SIZES_IN_MB {
            assert!(
                menu.contains(&format!("--fit-to={megabytes} %F")),
                "{megabytes} MB"
            );
        }
        assert!(menu.contains("Name=Fit to 50 MB\nExec=\"/usr/bin/compressO\" --fit-to=custom %F"));
        assert!(menu.contains("--change-fit-size %F"));
        assert!(menu.contains("--remove-metadata %F"));
        // Every action listed is defined, & the other way round
        let actions = menu
            .lines()
            .find_map(|line| line.strip_prefix("Actions="))
            .unwrap();
        let listed = actions.trim_end_matches(';').split(';').count();
        assert_eq!(listed, menu.matches("[Desktop Action ").count());
    }

    #[test]
    fn kde_action_ids_sort_in_menu_order_as_text() {
        // Dolphin sorts the ids as text (item1, item10, item2… put "Make smaller by 90%" second)
        let menu = contents_of(&entry_files(Path::new(EXECUTABLE), YOUR_SIZE), KDE_SERVICE_MENU);
        let listed = menu
            .lines()
            .find_map(|line| line.strip_prefix("Actions="))
            .unwrap();
        let ids: Vec<&str> = listed.split(';').filter(|id| !id.is_empty()).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted);
    }

    // Nautilus passes bare names and the AppImage changes folder, so the app must get full paths.
    // Runs the script with `sh`, so not on Windows
    #[cfg(unix)]
    #[test]
    fn a_nautilus_script_passes_full_paths() {
        let folder = std::env::temp_dir().join(format!("rc-nautilus-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // The script prints the folder as `$PWD` sees it, with links resolved (on macOS the temporary
        // folder `/var/...` is a link to `/private/var/...`)
        let folder = std::fs::canonicalize(&folder).unwrap();
        let script = nautilus_script(PathBuf::from("check"), "printf", "'%s\\n'");
        let script_path = folder.join("check.sh");
        std::fs::write(&script_path, script.contents).unwrap();
        let output = std::process::Command::new("sh")
            .arg(&script_path)
            .args(["clip one.mp4", "/elsewhere/two.mp4"])
            .current_dir(&folder)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let printed = String::from_utf8(output.stdout).unwrap();
        assert_eq!(
            printed,
            format!("{}/clip one.mp4\n/elsewhere/two.mp4\n", folder.display())
        );
    }

    #[test]
    fn nautilus_scripts_make_the_windows_submenus() {
        let files = entry_files(Path::new(EXECUTABLE), YOUR_SIZE);
        let quick = contents_of(&files, "nautilus/scripts/rc-compress/Quick Compress");
        assert_eq!(
            quick,
            format!("#!/bin/sh\n{NAUTILUS_FULL_PATHS}exec '/usr/bin/compressO' --quick-compress \"$@\"\n")
        );
        let half = contents_of(
            &files,
            "nautilus/scripts/rc-compress/Make smaller by/50 percent",
        );
        assert!(half.contains("--compress-by=50 \"$@\""));
        let custom = contents_of(
            &files,
            "nautilus/scripts/rc-compress/Fit to/50 MB",
        );
        assert!(custom.contains("--fit-to=custom"));
        let other = contents_of(&files, "nautilus/scripts/rc-compress/Fit to/Other size…");
        assert!(other.contains("--change-fit-size"));
        assert!(files
            .iter()
            .filter(|file| file.path.starts_with(NAUTILUS_SCRIPTS))
            .all(|file| file.is_executable));
    }

    #[test]
    fn nautilus_names_have_no_percent_sign_or_ordering_number() {
        // Nautilus leaves a script whose name has `%` out of its menu (checked in Files 46)
        let files = entry_files(Path::new(EXECUTABLE), YOUR_SIZE);
        for file in files
            .iter()
            .filter(|file| file.path.starts_with(NAUTILUS_SCRIPTS))
        {
            let name = file.path.to_string_lossy();
            assert!(!name.contains('%'), "{name}");
        }
        assert!(files
            .iter()
            .any(|file| file.path == Path::new(NAUTILUS_SCRIPTS).join("Remove metadata")));
    }

    #[test]
    fn scripts_an_earlier_version_wrote_are_replaced() {
        let folder =
            std::env::temp_dir().join(format!("rc-compress-old-scripts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let old = folder.join(NAUTILUS_SCRIPTS).join("2 Compress by/50%");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "#!/bin/sh\n").unwrap();
        let others = folder.join("nautilus/scripts/My own script");
        std::fs::write(&others, "#!/bin/sh\n").unwrap();

        let files = entry_files(Path::new(EXECUTABLE), YOUR_SIZE);
        write_entries(&folder, &files).unwrap();
        assert!(!old.exists(), "the old script is gone");
        assert!(folder
            .join(NAUTILUS_SCRIPTS)
            .join("Make smaller by/50 percent")
            .exists());
        assert!(others.exists(), "the user's own script stays");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_changed_size_replaces_its_script() {
        let folder =
            std::env::temp_dir().join(format!("rc-compress-new-size-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let sizes = folder.join(NAUTILUS_SCRIPTS).join("Fit to");
        write_entries(&folder, &entry_files(Path::new(EXECUTABLE), "50 MB")).unwrap();
        write_entries(&folder, &entry_files(Path::new(EXECUTABLE), "12.5 MB")).unwrap();
        assert!(sizes.join("12.5 MB").exists());
        assert!(!sizes.join("50 MB").exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn nemo_gets_four_actions() {
        let files = entry_files(Path::new(EXECUTABLE), YOUR_SIZE);
        let nemo: Vec<_> = files
            .iter()
            .filter(|file| file.path.starts_with(NEMO_ACTIONS))
            .collect();
        assert_eq!(nemo.len(), 4);
        assert!(nemo
            .iter()
            .all(|file| file.contents.contains("Exec='/usr/bin/compressO' --")));
        assert!(nemo
            .iter()
            .any(|file| file.contents.contains("--compress-by=50 %F")));
        assert!(nemo
            .iter()
            .any(|file| file.contents.contains("--fit-to=20 %F")));
    }

    #[test]
    fn the_switch_removes_exactly_what_it_wrote() {
        let files = entry_files(Path::new(EXECUTABLE), YOUR_SIZE);
        let removed = entry_paths();
        for file in &files {
            assert!(
                removed.iter().any(|path| file.path.starts_with(path)),
                "{}",
                file.path.display()
            );
        }
        // Nothing outside rc-compress's own entries: never the whole scripts or actions folder
        assert!(!removed.contains(&PathBuf::from("nautilus/scripts")));
        assert!(!removed.contains(&PathBuf::from(NEMO_ACTIONS)));
    }

    #[test]
    fn paths_with_quotes_and_spaces_stay_one_word() {
        assert_eq!(
            shell_quote("/home/jo/Jo's Apps/rc.AppImage"),
            r"'/home/jo/Jo'\''s Apps/rc.AppImage'"
        );
        assert_eq!(desktop_quote("/opt/my apps/rc"), "\"/opt/my apps/rc\"");
        assert_eq!(desktop_quote("/opt/$x\"y"), r#""/opt/\\$x\\"y""#);
    }

    #[test]
    fn writing_twice_changes_nothing_and_removing_leaves_other_entries() {
        let folder =
            std::env::temp_dir().join(format!("rc-compress-linux-menu-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let others = folder.join("nautilus/scripts/My own script");
        std::fs::create_dir_all(others.parent().unwrap()).unwrap();
        std::fs::write(&others, "#!/bin/sh\n").unwrap();

        let files = entry_files(Path::new(EXECUTABLE), YOUR_SIZE);
        write_entries(&folder, &files).unwrap();
        write_entries(&folder, &files).unwrap();
        for file in &files {
            assert_eq!(
                std::fs::read_to_string(folder.join(&file.path)).unwrap(),
                file.contents
            );
        }
        remove_entries(&folder).unwrap();
        for file in &files {
            assert!(!folder.join(&file.path).exists(), "{}", file.path.display());
        }
        assert!(others.exists());
        let _ = std::fs::remove_dir_all(&folder);
    }
}
