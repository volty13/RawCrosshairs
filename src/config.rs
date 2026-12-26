//! Read a small subset of Source console assignments. Never run or expand
//! aliases, binds, execs, or any other commands in the player's files.
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub scale: u32,
    pub rgb: [u8; 3],
    pub file: String,
    pub fov: Option<u32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scale: 32,
            rgb: [255; 3],
            file: String::new(),
            fov: None,
        }
    }
}

pub fn console() -> &'static str {
    r#"cl_crosshair_file ""; cl_crosshair_scale 32; cl_crosshair_red 255; cl_crosshair_green 255; cl_crosshair_blue 255; crosshair 1"#
}

pub fn read(tf: &Path) -> Config {
    let mut cfg = Config::default();
    let dir = tf.join("cfg");
    // Let explicit startup overrides take precedence over archived settings.
    for name in ["config.cfg", "autoexec.cfg", "overrides/autoexec.cfg"] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            cfg.apply(&String::from_utf8_lossy(&bytes));
        }
    }
    cfg
}

fn unquote(token: &str) -> Option<&str> {
    if let Some(tail) = token.strip_prefix('"') {
        tail.strip_suffix('"').filter(|s| !s.contains('"'))
    } else {
        (!token.contains(['"', ' ', '\t'])).then_some(token)
    }
}

impl Config {
    fn assignment(&mut self, command: &str) {
        let Some((key, raw)) = command.trim().split_once(char::is_whitespace) else {
            return;
        };
        let (Some(key), Some(value)) = (unquote(key), unquote(raw.trim())) else {
            return;
        };
        if key.eq_ignore_ascii_case("cl_crosshair_file") {
            self.file = value.to_owned();
            return;
        }
        let channel = [
            "cl_crosshair_red",
            "cl_crosshair_green",
            "cl_crosshair_blue",
        ]
        .iter()
        .position(|k| key.eq_ignore_ascii_case(k));
        let scale = key.eq_ignore_ascii_case("cl_crosshair_scale");
        let fov = key.eq_ignore_ascii_case("fov_desired");
        if channel.is_none() && !scale && !fov {
            return;
        }
        let Ok(n) = value.parse::<f64>() else { return };
        if !n.is_finite() || n < 0. || n > u32::MAX as f64 {
            return;
        }
        let n = n.round() as u32;
        if let Some(i) = channel {
            self.rgb[i] = n.min(255) as u8;
        } else if scale && n > 0 {
            self.scale = n;
        } else if fov && n > 0 {
            self.fov = Some(n);
        }
    }

    fn apply(&mut self, text: &str) {
        let text = text.trim_start_matches('\u{feff}');
        let b = text.as_bytes();
        let (mut start, mut i) = (0, 0);
        let mut quoted = false;
        while i < b.len() {
            match b[i] {
                b'\\' if quoted && matches!(b.get(i + 1), Some(b'"' | b'\\')) => {
                    i += 2;
                    continue;
                }
                b'"' => quoted = !quoted,
                b'/' if !quoted && b.get(i + 1) == Some(&b'/') => {
                    self.assignment(&text[start..i]);
                    while i < b.len() && !matches!(b[i], b'\r' | b'\n') {
                        i += 1;
                    }
                    start = i;
                    continue;
                }
                b'/' if !quoted && b.get(i + 1) == Some(&b'*') => {
                    self.assignment(&text[start..i]);
                    let Some(end) = text[i + 2..].find("*/") else {
                        return;
                    };
                    i += end + 4;
                    start = i;
                    continue;
                }
                b';' | b'\r' | b'\n' if !quoted => {
                    self.assignment(&text[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        if !quoted {
            self.assignment(&text[start..]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_direct_assignments_only() {
        let mut cfg = Config::default();
        cfg.apply("\u{feff}CL_CROSSHAIR_SCALE \"46.000\" // ; cl_crosshair_scale 9\r\n");
        cfg.apply(
            r#"
            alias scout "cl_crosshair_red 1;cl_crosshair_scale 20;cl_crosshair_blue 2"
            bind w "+forward; cl_crosshair_green 0"
            alias test "say \"test\"; cl_crosshair_scale 1"
            alias other "echo line
            cl_crosshair_scale 4"
            /* cl_crosshair_scale 32
            cl_crosshair_red 0 */
            // fov_desired 70
            "cl_crosshair_file" "custom dot"
            cl_crosshair_red 25 ; CL_CROSSHAIR_GREEN "17"; fov_desired 90
        "#,
        );
        assert_eq!(
            cfg,
            Config {
                scale: 46,
                rgb: [25, 17, 255],
                file: "custom dot".into(),
                fov: Some(90)
            }
        );
    }

    #[test]
    fn later_settings_and_console_reset() {
        let mut cfg = Config::default();
        cfg.apply("cl_crosshair_file default;cl_crosshair_blue 64; cl_crosshair_scale 42");
        cfg.apply("cl_crosshair_blue NaN; cl_crosshair_scale 46; cl_crosshair_red -10");
        assert_eq!(cfg.rgb, [255, 255, 64]);
        assert_eq!(cfg.scale, 46);
        assert_eq!(cfg.file, "default");
        cfg.apply(console());
        assert_eq!(cfg, Config::default());
        assert!(!console().contains(['\r', '\n']));
    }
}
