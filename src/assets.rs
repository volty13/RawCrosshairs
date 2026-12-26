use crate::{
    decode,
    raster::{self, Filter, Tint},
    vtf,
};
use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Source {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub opaque: bool,
    pub preferred: Filter,
}

impl Source {
    pub fn example() -> Self {
        let (pixels, width, height) = raster::example();
        Self {
            pixels,
            width,
            height,
            title: "Split dot".into(),
            opaque: false,
            preferred: Filter::Crisp,
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        const LIMIT: u64 = 32 * 1024 * 1024;
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            return Err("File exceeds the 32 MB import limit.".into());
        }
        let title = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(80)
            .collect();
        Self::from_bytes(&bytes, title)
    }

    pub fn from_bytes(bytes: &[u8], title: String) -> Result<Self, String> {
        let (pixels, width, height) = if bytes.starts_with(b"VTF\0") {
            decode::decode(bytes)?
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            let mut reader =
                image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png);
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(160 * 1024 * 1024);
            reader.limits(limits);
            let rgba = reader
                .decode()
                .map_err(|e| format!("Cannot decode PNG. {e}"))?
                .into_rgba8();
            let (w, h) = rgba.dimensions();
            (rgba.into_raw(), w, h)
        } else {
            return Err("Open a transparent PNG or a static VTF.".into());
        };
        if !pixels.as_chunks::<4>().0.iter().any(|p| p[3] > 0) {
            return Err("The entire image is transparent.".into());
        }
        let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
        let preferred = Filter::for_source(bytes, &pixels, width, height);
        Ok(Self {
            pixels,
            width,
            height,
            title,
            opaque,
            preferred,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    pub base: u32,
    pub scale: u32,
    pub tint: Tint,
    pub filter: Filter,
    /// Keep the resolved filter for exact export, and remember whether a
    /// later size change should automatically select a new one.
    pub auto: bool,
}
impl Settings {
    pub fn region(&self) -> u32 {
        ((self.base * self.scale + 16) / 32).clamp(1, 768)
    }
    pub fn size(&self) -> u32 {
        self.region().next_power_of_two().max(16)
    }
}

pub struct Baked {
    pub pixels: Vec<u8>,
    pub crop: Vec<u8>,
    pub visible: (u32, u32),
    pub settings: Settings,
}

impl Baked {
    /// Fast path for the editor. Reuse the exact shape and sample positions.
    pub fn recolored(&self, tint: Tint) -> Self {
        debug_assert_eq!(self.settings.tint, Tint::Original);
        let settings = Settings {
            tint,
            ..self.settings
        };
        let n = settings.region();
        let size = settings.size();
        let mut pixels = self.pixels.clone();
        raster::paint(&mut pixels, size, n, tint, settings.filter);
        let start = (size - n) / 2;
        let mut crop = Vec::with_capacity(self.crop.len());
        for y in 0..n {
            let i = (4 * ((start + y) * size + start)) as usize;
            crop.extend_from_slice(&pixels[i..i + 4 * n as usize]);
        }
        Self {
            settings,
            pixels,
            crop,
            visible: self.visible,
        }
    }

    pub fn build(src: &Source, settings: Settings) -> Self {
        let n = settings.region();
        let size = settings.size();
        let pixels = raster::bake(
            &src.pixels,
            src.width,
            src.height,
            n,
            size,
            settings.tint,
            settings.filter,
        );
        let start = (size - n) / 2;
        let mut crop = Vec::with_capacity((n * n * 4) as usize);
        let (mut l, mut r, mut t, mut b) = (n, 0, n, 0);
        for y in 0..n {
            let idx = (4 * ((start + y) * size + start)) as usize;
            let row = &pixels[idx..idx + 4 * n as usize];
            crop.extend_from_slice(row);
            for (x, p) in row.as_chunks::<4>().0.iter().enumerate() {
                if p[3] != 0 {
                    l = l.min(x as u32);
                    r = r.max(x as u32 + 1);
                    t = t.min(y);
                    b = b.max(y + 1);
                }
            }
        }
        Self {
            pixels,
            crop,
            visible: (r.saturating_sub(l), b.saturating_sub(t)),
            settings,
        }
    }

    pub fn name(&self, label: &str) -> String {
        let raw = label
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() {
                    ch.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .take(32)
            .collect::<String>();
        let clean = raw.trim_matches('_');
        let clean = if clean.is_empty() { "crosshair" } else { clean };
        let mode = match self.settings.tint {
            Tint::Original => "original".to_owned(),
            Tint::Solid([r, g, b]) => format!("fill_{r:02x}{g:02x}{b:02x}"),
            Tint::Ink([r, g, b]) => format!("tint_{r:02x}{g:02x}{b:02x}"),
        };
        let filter = self.settings.filter.suffix();
        format!("rt_{clean}_{mode}_{}{filter}", self.settings.region())
    }

    /// Only write into a newly created directory. The script is a snippet,
    /// deliberately kept out of the game's scripts folder.
    pub fn export(&self, parent: &Path, label: &str) -> Result<PathBuf, String> {
        if self.visible.0 == 0 {
            return Err("No visible pixels. Increase the scale or choose Smooth.".into());
        }
        let n = self.settings.region();
        let size = self.settings.size();
        let vtf = vtf::encode(size, &self.pixels, self.settings.filter != Filter::Smooth)?;
        let base = self.name(label);
        let (name, dir) = (1..=999)
            .map(|i| {
                let name = if i == 1 {
                    base.clone()
                } else {
                    format!("{base}_{i}")
                };
                let dir = parent.join(&name);
                (name, dir)
            })
            .find_map(|(name, dir)| match fs::create_dir(&dir) {
                Ok(()) => Some(Ok((name, dir))),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e.to_string())),
            })
            .ok_or("Too many exports of this name. Choose a new folder.")??;
        let write = || -> std::io::Result<()> {
            let mat = dir.join("materials/vgui/replay/thumbnails");
            fs::create_dir_all(&mat)?;
            let store = |path: PathBuf, bytes: &[u8]| fs::File::create_new(path)?.write_all(bytes);
            store(mat.join(format!("{name}.vtf")), &vtf)?;
            store(
                mat.join(format!("{name}.vmt")),
                vtf::material(&name).as_bytes(),
            )?;
            store(
                dir.join("crosshair-block.txt"),
                vtf::script(&name, size, n).as_bytes(),
            )?;
            let png = fs::File::create_new(dir.join("preview.png"))?;
            image::ImageEncoder::write_image(
                image::codecs::png::PngEncoder::new(png),
                &self.crop,
                n,
                n,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(std::io::Error::other)?;
            store(dir.join("Read me.txt"),format!("Reticle   /   {name}\r\n\r\nThe PNG shows the selected {n} x {n} region of the {size} x {size} VTF.\r\n\r\nFor a weapon-script setup, close TF2 and back up your custom pack first.\r\nMerge the materials folder into that pack, keeping its subfolders. In an\r\nexisting complete weapon script, replace just the crosshair block inside\r\nTextureData with the contents of crosshair-block.txt. The snippet alone\r\nis not a weapon script. Reopen TF2.\r\n\r\nFor the baked size and color, use these console settings\r\n\r\ncl_crosshair_file \"\"\r\ncl_crosshair_scale 32\r\ncl_crosshair_red 255\r\ncl_crosshair_green 255\r\ncl_crosshair_blue 255\r\n\r\nThese apply globally. Some weapons share scripts or adjust their own scale.\r\n").as_bytes())?;
            Ok(())
        };
        write().map_err(|err| format!("Incomplete export at {}. {err}", dir.display()))?;
        Ok(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_to_green_vtf_export_round_trip() {
        let root = std::env::temp_dir().join(format!(
            "reticle-export-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let source = Source::example();
        let input = root.join("crosshair7.png");
        image::save_buffer(&input, &source.pixels, 64, 64, image::ColorType::Rgba8).unwrap();
        let src = Source::load(&input).unwrap();
        assert_eq!(src.pixels, source.pixels);
        let settings = Settings {
            base: 64,
            auto: false,
            scale: 46,
            tint: Tint::Ink([0, 255, 0]),
            filter: Filter::Sharp,
        };
        let baked = Baked::build(&src, settings);
        let folder = baked.export(&root, "crosshair7").unwrap();
        let second = baked.export(&root, "crosshair7").unwrap();
        assert_ne!(folder, second);
        let base = folder.file_name().unwrap().to_string_lossy();
        let mat = folder.join("materials/vgui/replay/thumbnails");
        let loaded = Source::load(&mat.join(format!("{base}.vtf"))).unwrap();
        assert_eq!((loaded.width, loaded.height), (128, 128));
        assert_eq!(loaded.pixels, baked.pixels);
        assert!(loaded.pixels.as_chunks::<4>().0.contains(&[0, 255, 0, 255]));
        assert!(loaded.pixels.as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
        assert_eq!(loaded.pixels[3], 0);
        assert_eq!(
            Source::load(&folder.join("preview.png")).unwrap().pixels,
            baked.crop
        );
        assert!(fs::read_to_string(folder.join("crosshair-block.txt"))
            .unwrap()
            .contains("\"width\" \"92\""));
        assert!(mat.join(format!("{base}.vmt")).exists());
        assert_eq!(Source::load(&input).unwrap().pixels, source.pixels);
        fs::remove_dir_all(root).unwrap();
    }
}
