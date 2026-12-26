//! TF2 HUD sampling with half-texel insets in both the HUD and VGUI.
//! The scale-46 captures agree with a full texture span of (S-1)^2/S.
//! The stock crosshairs instead use a small region of a 128 px sheet.

pub type Origin = Option<[u8; 2]>;
fn span(side: f64, origin: Origin) -> (f64, [f64; 2]) {
    if let Some(offset) = origin {
        (
            (side - 1.) * 127. / 128.,
            offset.map(|v| 0.5 - (v as f64 + side * 0.5) / 128.),
        )
    } else {
        ((side - 1.).powi(2) / side, [0.; 2])
    }
}

/// Straight RGBA8 in and out. Interpolate RGB in linear light independently of
/// alpha, as a GPU does for this shader. Preserve RGB in transparent texels.
pub fn preview(pixels: &[u8], side: u32, region: u32, point: bool, origin: Origin) -> Vec<u8> {
    let (s, n) = (side as usize, region as usize);
    if !(1..=4096).contains(&s) || !(1..=4096).contains(&n) || pixels.len() != 4 * s * s {
        return Vec::new();
    }
    let src = pixels.as_chunks::<4>().0;
    let mut dst = vec![0; n * n * 4];
    let last = (s - 1) as f64;
    let (width, offset) = span(s as f64, origin);
    let step = width / n as f64;
    let position = |i: usize, delta: f64| {
        (last * 0.5 + delta + (i as f64 + 0.5 - n as f64 * 0.5) * step).clamp(0., last)
    };
    if point {
        let [cols, rows] = offset.map(|d| {
            (0..n)
                .map(|i| position(i, d).round() as usize)
                .collect::<Vec<_>>()
        });
        for (&y, row) in rows.iter().zip(dst.chunks_exact_mut(4 * n)) {
            for (&x, pixel) in cols.iter().zip(row.as_chunks_mut::<4>().0) {
                *pixel = src[y * s + x];
            }
        }
    } else {
        // The hardware filter resolves fractions to eight sub-texel bits.
        let [cols, rows] = offset.map(|d| {
            (0..n)
                .map(|i| {
                    let u = (position(i, d) * 256.0).round_ties_even() as usize;
                    let lo = u >> 8;
                    (lo, (lo + 1).min(s - 1), (u & 255) as f32 / 256.)
                })
                .collect::<Vec<_>>()
        });
        for (&(y0, y1, fy), row) in rows.iter().zip(dst.chunks_exact_mut(4 * n)) {
            for (&(x0, x1, fx), pixel) in cols.iter().zip(row.as_chunks_mut::<4>().0) {
                let a = src[y0 * s + x0];
                let b = src[y0 * s + x1];
                let c = src[y1 * s + x0];
                let d = src[y1 * s + x1];
                *pixel = if a == b && a == c && a == d {
                    a
                } else {
                    crate::blend::bilinear([a, b, c, d], fx, fy)
                };
            }
        }
    }
    dst
}

/// Match the source HUD's native sampled span with a scaled script rectangle.
/// Subrect coordinates are inset by half a texel by the HUD and remapped
/// by VGUI over the padded texture. Correct the center for odd widths.
pub fn material(
    name: &str,
    side: u32,
    size: u32,
    region: u32,
    origin: Origin,
    baked: bool,
) -> String {
    let base = crate::vtf::material(name);
    let s = f64::from(side);
    let p = f64::from(size);
    let d = f64::from(region);
    // Baked stock artwork already contains the sampled pixels, so undo
    // the HUD inset to avoid stretching its outermost strokes again.
    let (sampled, offset) = if baked { (s, [0.; 2]) } else { span(s, origin) };
    let input = (d - 1.) * (p - 1.) / p;
    let k = if input > 0. { sampled / input } else { 1. };
    let middle = f64::from((size - side) / 2) + s * 0.5;
    let center = 0.5 + (f64::from((size - region) / 2) + d * 0.5) * (p - 1.) / p;
    let [tx, ty] = offset.map(|d| (middle + d - k * center) / p);
    let line = format!(
        r#"    "$basetexturetransform" "center 0 0 scale {k:.10} {k:.10} rotate 0 translate {tx:.10} {ty:.10}""#
    );
    base.replace(
        "    \"$translucent\"",
        &format!("{line}\n    \"$translucent\""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(pixels: &[u8], side: u32, region: u32, point: bool) -> Vec<u8> {
        preview(pixels, side, region, point, None)
    }

    #[test]
    fn full_texture_insets_leave_symmetric_soft_edges_at_scale_46() {
        let mut src = vec![0; 64 * 64 * 4];
        for row in src.as_chunks_mut::<{ 64 * 4 }>().0 {
            row[25 * 4..39 * 4].fill(255);
        }
        let soft = sample(&src, 64, 92, false);
        let sharp = sample(&src, 64, 92, true);
        let row = soft.as_chunks::<4>().0;
        // Destination index 56 maps to source index 38 + 148/256.
        // The remaining 108/256 white contribution gives 108 alpha.
        assert_eq!(row[56], [174, 174, 174, 108]);
        assert_eq!(row[35], row[56]);
        assert_eq!(row[55], [255; 4]);
        assert_eq!(row[57], [0; 4]);
        assert_eq!(sharp.as_chunks::<4>().0[56], [0; 4]);
        assert_eq!(sharp.as_chunks::<4>().0[55], [255; 4]);
    }

    #[test]
    fn filter_keeps_straight_color_in_transparent_neighbors() {
        let source = [255, 0, 0, 0, 0, 0, 255, 255].repeat(2);
        assert_eq!(sample(&source, 2, 1, false), [188, 0, 188, 128]);
        assert_eq!(sample(&source, 2, 1, true), [0, 0, 255, 255]);
    }

    #[test]
    fn subrect_offsets_follow_the_shared_game_texture() {
        let (width, offset) = span(32., Some([0, 0]));
        assert_eq!(width, 31. * 127. / 128.);
        assert_eq!(offset, [0.375; 2]);
        assert_eq!(span(32., Some([64, 0])).1, [-0.125, 0.375]);
        let (_, center) = span(64., None);
        assert_eq!(center, [0., 0.]);
    }

    #[test]
    fn constant_and_invalid_inputs() {
        for point in [true, false] {
            let pixel = [1, 2, 3, 0];
            assert_eq!(sample(&pixel, 1, 3, point), pixel.repeat(9));
            assert!(sample(&[], 0, 32, point).is_empty());
            assert!(sample(&pixel, 1, 0, point).is_empty());
            assert!(sample(&pixel, 64, 92, point).is_empty());
        }
    }
}
