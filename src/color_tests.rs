use crate::{
    assets::{Baked, Settings, Source},
    decode,
    raster::{self, Filter, Tint},
    vtf,
};

fn check_colors(src: &Source, scale: u32, manual: Option<Filter>) {
    let mut s = Settings {
        native: false,
        base: src.width.max(src.height),
        scale,
        tint: Tint::Original,
        filter: src.preferred,
        auto: manual.is_none(),
    };
    s.filter = manual.unwrap_or_else(|| {
        raster::recommended(
            src.preferred,
            &src.pixels,
            src.width,
            src.height,
            s.region(),
        )
    });
    let context = format!("{} at {scale} with {:?}", src.title, s.filter);
    let bake = |tint| {
        let b = Baked::build(src, Settings { tint, ..s });
        let bytes = vtf::encode(s.size(), &b.pixels, s.filter != Filter::Smooth).unwrap();
        let (rgba, w, h) = decode::decode(&bytes).unwrap();
        assert_eq!((w, h), (s.size(), s.size()));
        assert!(rgba == b.pixels, "VTF changed pixels: {context} {tint:?}");
        b
    };
    let original = bake(Tint::Original);
    let check_repaint = |tint| {
        let colored = bake(tint);
        let editor = original.recolored(tint);
        assert_eq!(editor.settings, colored.settings);
        assert!(
            editor.crop == colored.crop && editor.pixels == colored.pixels,
            "Preview differed from export: {context}"
        );
        assert!(
            editor
                .pixels
                .iter()
                .skip(3)
                .step_by(4)
                .eq(original.pixels.iter().skip(3).step_by(4)),
            "Opacity changed: {context}"
        );
        colored
    };
    let white = check_repaint(Tint::Ink([255; 3]));
    assert_ne!(original.visible, (0, 0), "{context}");
    assert_eq!(original.visible, white.visible, "{context}");
    for (p, gray) in original
        .crop
        .as_chunks::<4>()
        .0
        .iter()
        .zip(white.crop.as_chunks::<4>().0)
    {
        assert_eq!(p[3], gray[3], "{context}");
        assert_eq!(gray[..3], [gray[0]; 3], "{context}");
        if p[3] != 0 {
            assert_eq!(gray[0], p[0].max(p[1]).max(p[2]), "{context}");
        }
        if p[3] != 0 && p[..3] == [0; 3] {
            assert_eq!(gray[0], 0, "Outline changed: {context}");
        }
    }

    // Every color has a full-strength channel. This lets us measure the exact
    // intensity of shaded ink separately from opacity, even on compressed VTFs.
    for rgb in [[0, 255, 0], [255, 0, 107], [0, 83, 255]] {
        let tinted = check_repaint(Tint::Ink(rgb));
        assert_eq!(tinted.visible, white.visible, "{context}");
        for (p, gray) in tinted
            .crop
            .as_chunks::<4>()
            .0
            .iter()
            .zip(white.crop.as_chunks::<4>().0)
        {
            assert_eq!(p[3], gray[3], "{context}");
            if p[3] == 0 {
                continue;
            }
            assert_eq!(p[0].max(p[1]).max(p[2]), gray[0], "{context} {rgb:?}");
            for c in 0..3 {
                let expected = ((rgb[c] as u16 * gray[0] as u16 + 127) / 255) as u8;
                assert_eq!(p[c], expected, "{context} {rgb:?} {p:?}");
            }
        }
    }
    if manual.is_some() {
        let rgb = [13, 255, 68];
        let solid = check_repaint(Tint::Solid(rgb));
        assert_eq!(solid.visible, original.visible, "{context}");
        for (p, q) in solid
            .crop
            .as_chunks::<4>()
            .0
            .iter()
            .zip(original.crop.as_chunks::<4>().0)
        {
            assert_eq!(p[3], q[3], "{context}");
            if q[3] != 0 {
                assert_eq!(p[..3], rgb, "{context}");
            }
        }
    }
}

#[test]
fn outlined_and_translucent_ink_preserve_shape_and_shading() {
    let mut src = Source::example();
    for pixel in src.pixels.as_chunks_mut::<4>().0 {
        if *pixel == [255; 4] {
            pixel.copy_from_slice(&[137, 137, 137, 102]);
        }
    }
    for filter in Filter::UI {
        for scale in [24, 32, 46] {
            check_colors(&Source::example(), scale, Some(filter));
            check_colors(&src, scale, Some(filter));
        }
        let s = Settings {
            native: false,
            base: 64,
            scale: 32,
            filter,
            tint: Tint::Ink([0, 255, 0]),
            auto: false,
        };
        let baked = Baked::build(&src, s);
        assert!(baked.crop.as_chunks::<4>().0.contains(&[0, 137, 0, 102]));
        assert!(baked.crop.as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
    }
}

#[test]
#[ignore = "Read-only integration check for the six installed crosshairs"]
fn detected_pack_color_invariance() {
    let custom = crate::steam::test_custom().expect("TF2 installation");
    assert!(custom.ends_with("tf/custom"));
    let scan = crate::scan::scan(custom.parent().unwrap());
    for name in [
        "crosshole1",
        "default_edit_new_outline",
        "ql_3",
        "smallcrosshair7",
        "smallcrosshair7OL",
        "sniper",
    ] {
        let src = scan
            .library
            .iter()
            .find(|s| s.title.eq_ignore_ascii_case(name))
            .expect(name);
        for scale in 8..=96 {
            check_colors(src, scale, None);
        }
        for filter in Filter::UI {
            check_colors(src, 46, Some(filter));
        }
    }
}
