//! TF2's alive scoreboard art in the order of the class tabs.
//! Decode the embedded PNGs once, including when there is no game installation.
use crate::catalog::CLASSES;
use eframe::egui::{ColorImage, Context, IconData, TextureHandle, TextureOptions};

const BADGES: [&[u8]; CLASSES.len()] = [
    include_bytes!("../icons/leaderboard_class_scout.png"),
    include_bytes!("../icons/leaderboard_class_soldier.png"),
    include_bytes!("../icons/leaderboard_class_pyro.png"),
    include_bytes!("../icons/leaderboard_class_demo.png"),
    include_bytes!("../icons/leaderboard_class_heavy.png"),
    include_bytes!("../icons/leaderboard_class_engineer.png"),
    include_bytes!("../icons/leaderboard_class_medic.png"),
    include_bytes!("../icons/leaderboard_class_sniper.png"),
    include_bytes!("../icons/leaderboard_class_spy.png"),
];

pub fn app_icon() -> IconData {
    let image = image::load_from_memory_with_format(
        include_bytes!("../icons/crosshair7.ico"),
        image::ImageFormat::Ico,
    )
    .expect("bundled Crosshair 7 icon")
    .into_rgba8();
    IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}

pub struct Artwork {
    pub logo: TextureHandle,
    pub badges: [TextureHandle; CLASSES.len()],
}

impl Artwork {
    pub fn new(ctx: &Context) -> Self {
        // Minify only the interface art. The crosshair preview has its own sampler.
        let sampling =
            TextureOptions::LINEAR.with_mipmap_mode(Some(eframe::egui::TextureFilter::Linear));
        let icon = app_icon();
        let logo = ctx.load_texture(
            "Crosshair 7",
            ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            sampling,
        );
        let badges = std::array::from_fn(|i| {
            let rgba = image::load_from_memory_with_format(BADGES[i], image::ImageFormat::Png)
                .expect("bundled TF2 scoreboard icon")
                .into_rgba8();
            ctx.load_texture(
                CLASSES[i],
                ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    &rgba,
                ),
                sampling,
            )
        });
        Self { logo, badges }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_scoreboard_and_app_icons_are_available_offline() {
        let art = Artwork::new(&Context::default());
        assert_eq!(art.logo.size(), [256, 256]);
        for (i, badge) in art.badges.iter().enumerate() {
            assert_eq!(badge.size(), [64, 64]);
            assert!(!BADGES[..i].contains(&BADGES[i]));
            let rgba = image::load_from_memory(BADGES[i]).unwrap().into_rgba8();
            assert!(rgba.pixels().any(|p| p[3] == 255));
            assert!(rgba.pixels().any(|p| p[3] == 0));
        }
    }
}
