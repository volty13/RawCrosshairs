use std::path::{Component, Path, PathBuf};

#[cfg(windows)]
fn steam_path() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegGetValueW(
            key: isize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut std::ffi::c_void,
            bytes: *mut u32,
        ) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut buffer = vec![0u16; 32768];
    let mut bytes = (buffer.len() * 2) as u32;
    const HKCU: isize = 0x80000001u32 as i32 as isize;
    // SAFETY: null-terminated key/value strings and a writable buffer of the
    // advertised byte length. RRF_RT_REG_SZ (2) requests only string data.
    let status = unsafe {
        RegGetValueW(
            HKCU,
            wide(r"Software\Valve\Steam").as_ptr(),
            wide("SteamPath").as_ptr(),
            2,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0)?;
    Some(PathBuf::from(OsString::from_wide(&buffer[..len])))
}

#[cfg(not(windows))]
fn steam_path() -> Option<PathBuf> {
    None
}

// Steam stores the path and installdir fields as quoted pairs, one per line.
fn pair(line: &str) -> Option<(&str, String)> {
    let (key, tail) = line.trim_start().strip_prefix('"')?.split_once('"')?;
    let mut chars = tail.trim_start().strip_prefix('"')?.chars().peekable();
    let mut value = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some((key, value)),
            '\\' if matches!(chars.peek(), Some('\\' | '"')) => value.push(chars.next()?),
            _ => value.push(c),
        }
    }
    None
}

fn tf_directory(library: &Path) -> Option<PathBuf> {
    let apps = library.join("steamapps");
    let manifest = std::fs::read_to_string(apps.join("appmanifest_440.acf")).unwrap_or_default();
    let name = manifest
        .lines()
        .filter_map(pair)
        .find(|(k, _)| k.eq_ignore_ascii_case("installdir"))
        .map(|(_, v)| v)
        .filter(|s| {
            let mut parts = Path::new(s).components();
            matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none()
        })
        .unwrap_or_else(|| "Team Fortress 2".into());
    let tf = apps.join("common").join(name).join("tf");
    let custom = tf.join("custom");
    if custom.is_dir() {
        Some(custom)
    } else {
        tf.is_dir().then_some(tf)
    }
}

/// Only inspect Steam's known library locations when the user requests it.
pub fn find_custom() -> Option<PathBuf> {
    let defaults = ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|p| PathBuf::from(p).join("Steam"));
    let mut checked = Vec::new();
    for steam in steam_path()
        .into_iter()
        .chain(defaults)
        .filter(|p| p.is_absolute())
    {
        let settings =
            std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
        let paths = settings
            .lines()
            .filter_map(pair)
            .filter(|(k, _)| k.eq_ignore_ascii_case("path") || k.parse::<u32>().is_ok())
            .map(|(_, path)| PathBuf::from(path))
            .filter(|p| p.is_absolute());
        for library in std::iter::once(steam).chain(paths) {
            if checked.contains(&library) {
                continue;
            }
            if let Some(tf) = tf_directory(&library) {
                return Some(tf);
            }
            checked.push(library);
        }
    }
    None
}

#[cfg(test)]
pub fn test_custom() -> Option<PathBuf> {
    std::env::var_os("RETICLE_TEST_TF")
        .map(|dir| PathBuf::from(dir).join("custom"))
        .or_else(find_custom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_steam_fields() {
        assert_eq!(
            pair(r#"  "path"  "D:\\My Games\\SteamLibrary"  "#),
            Some(("path", r"D:\My Games\SteamLibrary".to_owned()))
        );
        assert_eq!(
            pair(r#""1" "E:\Steam""#),
            Some(("1", r"E:\Steam".to_owned()))
        );
        assert_eq!(
            pair(r#""installdir" "Team Fortress 2""#),
            Some(("installdir", "Team Fortress 2".to_owned()))
        );
        assert_eq!(pair(r#""path" "unfinished"#), None);
        assert_eq!(pair(r#"  "apps""#), None);
    }
}
