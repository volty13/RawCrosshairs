//! Local UI preferences. Only display names are stored, never image bytes,
//! installation details, or the paths of imported files.
use std::collections::BTreeSet;

const RECENT: usize = 12;
const FAVORITES: usize = 2048;
const TITLE_BYTES: usize = 512;
const MAX_BYTES: usize = 64 + (RECENT + FAVORITES) * (TITLE_BYTES + 4);

#[derive(Default, Clone)]
pub struct Prefs {
    pub dark: bool,
    pub favorites: BTreeSet<String>,
    pub recent: Vec<String>,
}

fn display_name(name: &str) -> bool {
    name.len() <= TITLE_BYTES
        && !name.trim().is_empty()
        && !name.chars().any(char::is_control)
        && !name.contains(['\\', '/'])
}

impl Prefs {
    pub fn remember(&mut self, title: &str) {
        if display_name(title) {
            self.recent.retain(|s| s != title);
            self.recent.insert(0, title.to_owned());
            self.recent.truncate(RECENT);
        }
    }

    fn encode(&self) -> String {
        let mut data = String::from("RawCrosshairs 1\n");
        data.push_str(if self.dark { "dark\n" } else { "light\n" });
        for title in self
            .favorites
            .iter()
            .filter(|s| display_name(s))
            .take(FAVORITES)
        {
            data.push_str("F\t");
            data.push_str(title);
            data.push('\n');
        }
        for title in self.recent.iter().filter(|s| display_name(s)).take(RECENT) {
            data.push_str("R\t");
            data.push_str(title);
            data.push('\n');
        }
        data
    }

    fn decode(data: &str) -> Self {
        let mut lines = data.lines();
        if data.len() > MAX_BYTES || lines.next() != Some("RawCrosshairs 1") {
            return Self::default();
        }
        let mut prefs = Self {
            dark: lines.next() == Some("dark"),
            ..Self::default()
        };
        for line in lines.take(FAVORITES + RECENT) {
            let Some((kind, title)) = line.split_once('\t') else {
                continue;
            };
            if !display_name(title) {
                continue;
            }
            match kind {
                "F" if prefs.favorites.len() < FAVORITES => {
                    prefs.favorites.insert(title.to_owned());
                }
                "R" if prefs.recent.len() < RECENT && !prefs.recent.iter().any(|s| s == title) => {
                    prefs.recent.push(title.to_owned());
                }
                _ => {}
            }
        }
        prefs
    }
}

#[cfg(not(test))]
mod disk {
    use super::{Prefs, MAX_BYTES};
    use std::{
        env, fs,
        io::{Read, Write},
        path::PathBuf,
    };

    fn directory() -> Result<PathBuf, String> {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|root| root.is_absolute())
            .map(|root| root.join("RawCrosshairs"))
            .ok_or_else(|| "Local application data folder unavailable.".to_owned())
    }

    impl Prefs {
        pub fn load() -> Self {
            let Ok(dir) = directory() else {
                return Self::default();
            };
            let Ok(file) = fs::File::open(dir.join("preferences.txt")) else {
                return Self::default();
            };
            let mut data = String::new();
            if file
                .take(MAX_BYTES as u64 + 1)
                .read_to_string(&mut data)
                .is_err()
            {
                return Self::default();
            }
            Self::decode(&data)
        }

        pub fn save(&self) -> Result<(), String> {
            let dir = directory()?;
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            // Replace the previous file only after the new one is complete.
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let tmp = dir.join(format!("preferences-{}-{stamp}.tmp", std::process::id()));
            let mut file = fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
            let write = file.write_all(self.encode().as_bytes());
            drop(file);
            write
                .and_then(|_| fs::rename(&tmp, dir.join("preferences.txt")))
                .map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    format!("Could not save preferences. {e}")
                })
        }
    }
}

#[cfg(test)]
impl Prefs {
    pub fn load() -> Self {
        Self::default()
    }
    pub fn save(&self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_recents_roundtrip_newest_first() {
        let mut prefs = Prefs::load();
        prefs.dark = true;
        prefs.favorites.insert("Dot · 青".into());
        for i in 0..15 {
            prefs.remember(&format!("Cross {i}"));
        }
        prefs.remember("Cross 9");
        let restored = Prefs::decode(&prefs.encode());
        assert!(restored.dark);
        assert_eq!(restored.favorites, prefs.favorites);
        assert_eq!(restored.recent.len(), RECENT);
        assert_eq!(&restored.recent[..2], ["Cross 9", "Cross 14"]);
        assert_eq!(restored.recent[11], "Cross 3");
        assert_eq!(restored.recent, prefs.recent);
        prefs.save().unwrap();
        assert!(Prefs::load().recent.is_empty());
    }

    #[test]
    fn ignores_invalid_or_duplicate_records() {
        let prefs = Prefs::decode(
            "RawCrosshairs 1\nlight\nR\tDot\nR\tDot\nF\tD:\\tmp\\shape.png\nF\tbad\tlabel\n",
        );
        assert_eq!(prefs.recent, ["Dot"]);
        assert!(prefs.favorites.is_empty());
        let mut oversized = String::from("RawCrosshairs 1\ndark\n");
        oversized.push_str(&"X".repeat(MAX_BYTES));
        assert!(!Prefs::decode(&oversized).dark);
    }
}
