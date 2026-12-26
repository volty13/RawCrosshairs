//! Offline crosshair collection. The packaged data is built from the supplied
//! VTFs. Dynamic textures keep the exact original bytes and material proxies.
use crate::{
    assets::{Settings, Source},
    decode,
    raster::{Filter, Tint},
    vtf,
};
use flate2::read::ZlibDecoder;
use std::io::Read;

struct Entry {
    name: &'static str,
    side: u32,
    frames: u16,
    point: bool,
    rgba: &'static [u8],
    original: &'static [u8],
    original_size: usize,
}
include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Static,
    Hidden,
    Reactive(&'static str),
}

fn unpack(bytes: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    ZlibDecoder::new(bytes)
        .take(len as u64 + 1)
        .read_to_end(&mut out)
        .expect("Embedded crosshair data");
    assert_eq!(out.len(), len);
    out
}
impl Entry {
    fn source(&self) -> Source {
        let pixels = unpack(self.rgba, (4 * self.side * self.side) as usize);
        let preferred = if self.point {
            Filter::Sharp
        } else {
            Filter::for_source(&[], &pixels, self.side, self.side)
        };
        let kind = if self.frames > 1 {
            Kind::Reactive(self.name)
        } else if self.name == "None" {
            Kind::Hidden
        } else {
            Kind::Static
        };
        Source {
            origin: None,
            point: self.point,
            pixels,
            width: self.side,
            height: self.side,
            title: self.name.into(),
            opaque: false,
            preferred,
            kind,
        }
    }
    fn bytes(&self) -> Vec<u8> {
        unpack(self.original, self.original_size)
    }
}

// Never infer a special type from a filename in an external pack.
pub fn recognized(bytes: &[u8]) -> Option<Source> {
    ENTRIES
        .iter()
        .find(|e| e.original_size == bytes.len() && !e.original.is_empty() && e.bytes() == bytes)
        .map(Entry::source)
}

pub fn merge(library: &mut Vec<Source>) -> Vec<usize> {
    let installed = library.len();
    ENTRIES
        .iter()
        .map(|entry| {
            let src = entry.source();
            let same = library[..installed].iter().position(|old| {
                old.title.eq_ignore_ascii_case(&src.title)
                    && old.kind == src.kind
                    && old.origin == src.origin
                    && old.point == src.point
                    && old.width == src.width
                    && old.height == src.height
                    && old.preferred == src.preferred
                    && old.pixels == src.pixels
            });
            if let Some(i) = same {
                library[i].title = src.title;
                i
            } else {
                let i = library.len();
                library.push(src);
                i
            }
        })
        .collect()
}

impl Kind {
    fn entry(self) -> Option<&'static Entry> {
        let name = match self {
            Self::Static => return None,
            Self::Hidden => "None",
            Self::Reactive(name) => name,
        };
        ENTRIES.iter().find(|e| e.name == name)
    }
    pub fn fixed(self) -> Option<Settings> {
        let e = self.entry()?;
        Some(Settings {
            native: false,
            base: e.side,
            scale: 32,
            tint: Tint::Original,
            filter: if e.point {
                Filter::Sharp
            } else {
                Filter::Smooth
            },
            auto: false,
        })
    }
    pub fn frames(self) -> u16 {
        self.entry().map_or(1, |e| e.frames)
    }
    pub fn raw(self) -> Option<Vec<u8>> {
        self.entry().map(Entry::bytes)
    }
    pub fn material(self, stem: &str) -> String {
        let Self::Reactive(name) = self else {
            return vtf::material(stem);
        };
        let vmt = match name {
            "crossanim_basic" => include_str!("../defaults/crossanim_basic.vmt"),
            "crossanim_basicOL" => include_str!("../defaults/crossanim_basicOL.vmt"),
            "crossanim_grad" => include_str!("../defaults/crossanim_grad.vmt"),
            _ => unreachable!("Only bundled reactive crosshairs"),
        };
        vmt.replace(name, stem)
    }
}

#[derive(Default)]
pub struct Motion {
    pub frame: u16,
    loaded: Kind,
    data: Vec<u8>,
}
impl Motion {
    pub fn image(&mut self, src: &Source) -> Option<Source> {
        if self.loaded != src.kind {
            self.data = Vec::new();
            self.loaded = src.kind;
            self.frame = 0;
        }
        if self.frame == 0 || !matches!(src.kind, Kind::Reactive(_)) {
            return None;
        }
        if self.data.is_empty() {
            self.data = src.kind.raw()?;
        }
        let (pixels, width, height) = decode::decode_frame(&self.data, self.frame as usize).ok()?;
        Some(Source {
            origin: None,
            point: src.point,
            pixels,
            width,
            height,
            title: format!("{} frame {}", src.title, self.frame + 1),
            opaque: false,
            preferred: src.preferred,
            kind: Kind::Static,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_packaged_sources_and_specials() {
        let mut library = vec![];
        let ids = merge(&mut library);
        assert_eq!(ids.len(), 197);
        assert_eq!(library.len(), 197);
        let mut frames = 0;
        let mut hidden = 0;
        for src in &library {
            let visible = src.pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
            assert_eq!(visible, src.kind != Kind::Hidden, "{}", src.title);
            if src.kind == Kind::Hidden {
                hidden += 1;
            }
            if let Some(raw) = src.kind.raw() {
                assert_eq!(recognized(&raw).unwrap().kind, src.kind);
                let material = src.kind.material("rt_check");
                assert!(material.contains("rt_check"));
                if let Kind::Reactive(_) = src.kind {
                    assert!(material.contains("PlayerSpeed"));
                    for i in 0..src.kind.frames() {
                        let decoded = decode::decode_frame(&raw, i as usize).unwrap();
                        assert!(decoded.0.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
                        if i == 0 {
                            assert_eq!(src.pixels, decoded.0);
                        }
                        frames += 1;
                    }
                }
            }
        }
        assert_eq!((hidden, frames), (1, 577));
        assert_eq!(merge(&mut library), ids);
        assert_eq!(library.len(), 197);
    }
    #[test]
    fn custom_version_with_the_same_name_survives() {
        let mut edited = ENTRIES[0].source();
        edited.pixels[3] ^= 1;
        let mut library = vec![edited.clone()];
        let ids = merge(&mut library);
        assert_ne!(ids[0], 0);
        assert_eq!(library[0].pixels, edited.pixels);
        assert_eq!(library.len(), 198);
    }
}
