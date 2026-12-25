//! The name of the user's size in Explorer's right-click menu ("Fit to > 50 MB"). The installer adds the menu
//! (`src-tauri/windows/hooks.nsh`); the app renames this one item when the size changes in Settings ->
//! Right-click Menu, & at each start.
use windows_sys::Win32::System::Registry::{
    RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

/// The menu on files & on folders; must match RC_MENU_KEY & RC_FOLDER_MENU_KEY in `hooks.nsh`
const MENU_KEYS: [&str; 2] = [
    r"Software\Classes\*\shell\rc-compress",
    r"Software\Classes\Directory\shell\rc-compress",
];
/// The item, under each of them (checked by `scripts/test-explorer-menu.mjs`)
const FIT_SIZE_ITEM: &str = r"shell\30fit\shell\80yours";
const NAME_VALUE: &str = "MUIVerb";

/// Names the item after the user's size, e.g. "50 MB"
pub fn set_name(name: &str) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|err| err.to_string())?;
    for menu in MENU_KEYS {
        rename(&format!(r"{menu}\{FIT_SIZE_ITEM}"), &executable.to_string_lossy(), name)?;
    }
    Ok(())
}

/// Renames the item at `key`, unless it isn't there or runs another copy of the app than `executable`
/// (e.g. this is a development build)
fn rename(key: &str, executable: &str, name: &str) -> Result<(), String> {
    let command = read(&format!(r"{key}\command"), "").unwrap_or_default();
    let is_ours = command
        .to_lowercase()
        .starts_with(&format!("\"{}\"", executable.to_lowercase()));
    if !is_ours || read(key, NAME_VALUE).as_deref() == Some(name) {
        return Ok(());
    }
    write(key, NAME_VALUE, name)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A text of the current user's registry (`value` empty: the key's default); `None` when it has none
fn read(key: &str, value: &str) -> Option<String> {
    /// More than the longest command: a path & a menu option
    const MAX_LENGTH: usize = 2048;
    let mut text = [0u16; MAX_LENGTH];
    let mut size = std::mem::size_of_val(&text) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != 0 {
        return None;
    }
    let end = text.iter().position(|unit| *unit == 0)?;
    Some(String::from_utf16_lossy(&text[..end]))
}

fn write(key: &str, value: &str, text: &str) -> Result<(), String> {
    let data = wide(text);
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * std::mem::size_of::<u16>()) as u32,
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32).to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Registry::RegDeleteTreeW;

    /// A key of its own, away from the real menu
    fn test_key(name: &str) -> String {
        format!(r"Software\rc-compress-test-{}\{name}", std::process::id())
    }

    fn delete_test_keys() {
        let key = format!(r"Software\rc-compress-test-{}", std::process::id());
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&key).as_ptr()) };
    }

    #[test]
    fn renames_only_the_item_of_this_copy_of_the_app() {
        let executable = r"C:\Apps\rc-compress\compressO.exe";
        let ours = test_key("ours");
        let others = test_key("others");
        let missing = test_key("missing");
        for (key, path) in [(&ours, executable), (&others, r"C:\Other\compressO.exe")] {
            write(key, NAME_VALUE, "50 MB").unwrap();
            write(&format!(r"{key}\command"), "", &format!("\"{path}\" --fit-to=custom \"%1\"")).unwrap();
        }
        for key in [&ours, &others, &missing] {
            rename(key, executable, "12.5 MB").unwrap();
        }
        let names = [&ours, &others, &missing].map(|key| read(key, NAME_VALUE));
        delete_test_keys();
        assert_eq!(names, [Some("12.5 MB".into()), Some("50 MB".into()), None]);
    }
}
