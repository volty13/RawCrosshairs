//! Read-only Source VPK directory index. Only the requested file's payload
//! is read, and archive entry names are never treated as OS paths.
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const EMBEDDED: u16 = 0x7fff;
const MAX_TREE: usize = 128 * 1024 * 1024;
const MAX_FILE: usize = 32 * 1024 * 1024;

#[derive(Debug)]
struct Entry {
    preload_at: u64,
    preload: u16,
    archive: u16,
    offset: u32,
    length: u32,
}

#[derive(Debug)]
pub struct Vpk {
    path: PathBuf,
    data_start: u64,
    data_size: u64,
    entries: BTreeMap<String, Entry>,
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N], String> {
    let (a, b) = bytes
        .split_first_chunk::<N>()
        .ok_or("Truncated VPK entry")?;
    *bytes = b;
    Ok(*a)
}

fn token<'a>(bytes: &mut &'a [u8]) -> Result<&'a str, String> {
    let n = bytes
        .iter()
        .take(4097)
        .position(|&b| b == 0)
        .ok_or("Invalid VPK name")?;
    let part = &bytes[..n];
    *bytes = &bytes[n + 1..];
    // Unknown encodings in unrelated names must not hide valid assets.
    Ok(std::str::from_utf8(part).unwrap_or("\u{fffd}"))
}

fn key(name: &str) -> Option<String> {
    let path = name.replace('\\', "/").to_ascii_lowercase();
    if path.contains([':', '\0', '\u{fffd}'])
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return None;
    }
    Some(path)
}

impl Vpk {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let total = file.metadata().map_err(|e| e.to_string())?.len();
        let mut header = [0; 12];
        file.read_exact(&mut header)
            .map_err(|_| "Truncated VPK header")?;
        let mut h = &header[..];
        if u32::from_le_bytes(take(&mut h)?) != 0x55aa1234 {
            return Err("Missing VPK signature".into());
        }
        let version = u32::from_le_bytes(take(&mut h)?);
        let tree_len = u32::from_le_bytes(take(&mut h)?) as usize;
        if !(1..=MAX_TREE).contains(&tree_len) {
            return Err("Invalid or oversized VPK directory".into());
        }
        let header_len = match version {
            1 => 12,
            2 => 28,
            _ => return Err(format!("Unsupported VPK version {version}")),
        };
        let data_start = header_len + tree_len as u64;
        let available = total
            .checked_sub(data_start)
            .ok_or("Truncated VPK directory")?;
        let data_size = if version == 2 {
            let mut extra = [0; 16];
            file.read_exact(&mut extra)
                .map_err(|_| "Truncated VPK 2 header")?;
            let size = u32::from_le_bytes(take(&mut &extra[..])?) as u64;
            if size > available {
                return Err("Truncated VPK data section".into());
            }
            size
        } else {
            available
        };
        let mut tree = vec![0; tree_len];
        file.read_exact(&mut tree)
            .map_err(|_| "Could not read VPK directory")?;
        let mut bytes = &tree[..];
        let mut entries = BTreeMap::new();
        let mut name_budget = 64 * 1024 * 1024usize;
        loop {
            let ext = token(&mut bytes)?;
            if ext.is_empty() {
                break;
            }
            loop {
                let dir = token(&mut bytes)?;
                if dir.is_empty() {
                    break;
                }
                loop {
                    let stem = token(&mut bytes)?;
                    if stem.is_empty() {
                        break;
                    }
                    let _crc = take::<4>(&mut bytes)?;
                    let preload = u16::from_le_bytes(take(&mut bytes)?);
                    let archive = u16::from_le_bytes(take(&mut bytes)?);
                    let offset = u32::from_le_bytes(take(&mut bytes)?);
                    let length = u32::from_le_bytes(take(&mut bytes)?);
                    if take::<2>(&mut bytes)? != [0xff, 0xff] {
                        return Err("Invalid VPK entry terminator".into());
                    }
                    let preload_at = data_start - bytes.len() as u64;
                    bytes = bytes
                        .get(preload as usize..)
                        .ok_or("Truncated VPK preload")?;
                    if entries.len() >= 600_000 {
                        return Err("Too many VPK entries".into());
                    }
                    name_budget = name_budget
                        .checked_sub(dir.len() + stem.len() + ext.len() + 2)
                        .ok_or("VPK paths exceed the size limit")?;
                    let mut name = String::new();
                    if dir != " " {
                        name.push_str(dir);
                        name.push('/');
                    }
                    name.push_str(stem);
                    if ext != " " {
                        name.push('.');
                        name.push_str(ext);
                    }
                    if let Some(name) = key(&name) {
                        entries.entry(name).or_insert(Entry {
                            preload_at,
                            preload,
                            archive,
                            offset,
                            length,
                        });
                    }
                }
            }
        }
        Ok(Self {
            path: path.to_owned(),
            data_start,
            data_size,
            entries,
        })
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    fn archive_path(&self, index: u16) -> Result<PathBuf, String> {
        let stem = self
            .path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("Invalid VPK filename")?;
        let base = stem
            .get(..stem.len().saturating_sub(4))
            .filter(|s| !s.is_empty() && stem[s.len()..].eq_ignore_ascii_case("_dir"))
            .ok_or("Multipart VPK must be opened via its _dir.vpk file")?;
        Ok(self.path.with_file_name(format!("{base}_{index:03}.vpk")))
    }

    pub fn read(&self, relative: &str) -> Result<Vec<u8>, String> {
        let name = key(relative).ok_or("Invalid VPK path")?;
        let e = self
            .entries
            .get(&name)
            .ok_or_else(|| format!("{name} missing from VPK"))?;
        let pre = e.preload as usize;
        let size = pre
            .checked_add(e.length as usize)
            .filter(|&n| n <= MAX_FILE)
            .ok_or("VPK asset exceeds 32 MiB")?;
        let mut result = vec![0; size];
        let read_at = |path: &Path, at: u64, dst: &mut [u8]| -> Result<(), String> {
            let mut f = File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
            f.seek(SeekFrom::Start(at))
                .and_then(|_| f.read_exact(dst))
                .map_err(|err| format!("Cannot read {name} in {}: {err}", path.display()))
        };
        if pre != 0 {
            read_at(&self.path, e.preload_at, &mut result[..pre])?;
        }
        if e.length != 0 {
            let offset = e.offset as u64;
            if e.archive == EMBEDDED {
                // In v2, the signature and digest sections can follow the data.
                if offset + e.length as u64 > self.data_size {
                    return Err("VPK asset exceeds the data section".into());
                }
                read_at(&self.path, self.data_start + offset, &mut result[pre..])?;
            } else {
                read_at(&self.archive_path(e.archive)?, offset, &mut result[pre..])?;
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn fixture(version: u32, chunk: u16, len: u32) -> Vec<u8> {
        let mut tree = b"TXT\0Scripts\0Cross\0".to_vec();
        tree.extend([0u8; 4]);
        tree.extend(3u16.to_le_bytes());
        tree.extend(chunk.to_le_bytes());
        tree.extend(2u32.to_le_bytes());
        tree.extend(len.to_le_bytes());
        tree.extend(b"\xff\xffabc\0\0\0");
        let mut bytes = Vec::new();
        for n in [0x55aa1234, version, tree.len() as u32] {
            bytes.extend(n.to_le_bytes());
        }
        if version == 2 {
            bytes.extend(5u32.to_le_bytes());
            bytes.extend([0u8; 12]);
        }
        bytes.extend(tree);
        bytes.extend(b"--def");
        bytes
    }

    #[test]
    fn reads_embedded_preload_and_numbered_archives() {
        let dir = std::env::temp_dir().join(format!(
            "reticle-vpk-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("sample_dir.vpk");
        for version in [1, 2] {
            fs::write(&path, fixture(version, EMBEDDED, 3)).unwrap();
            let v = Vpk::open(&path).unwrap();
            assert_eq!(v.paths().collect::<Vec<_>>(), ["scripts/cross.txt"]);
            assert_eq!(v.read("SCRIPTS\\cross.txt").unwrap(), b"abcdef");
            assert!(v.read("../scripts/cross.txt").is_err());
        }
        fs::write(&path, fixture(2, 7, 3)).unwrap();
        let v = Vpk::open(&path).unwrap();
        assert!(v.read("scripts/cross.txt").is_err());
        fs::write(dir.join("sample_007.vpk"), b"==ghi").unwrap();
        assert_eq!(v.read("scripts/cross.txt").unwrap(), b"abcghi");
        fs::write(&path, fixture(1, 9, 0)).unwrap();
        assert_eq!(
            Vpk::open(&path).unwrap().read("scripts/cross.txt").unwrap(),
            b"abc"
        );
        let mut bad = fixture(2, EMBEDDED, 4);
        bad.push(0);
        fs::write(&path, bad).unwrap();
        assert!(Vpk::open(&path).unwrap().read("scripts/cross.txt").is_err());
        fs::write(&path, &fixture(1, EMBEDDED, 3)[..18]).unwrap();
        assert!(Vpk::open(&path).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
