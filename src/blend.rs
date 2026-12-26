//! Composite a straight-alpha sRGB texture over an opaque sRGB background.

use std::sync::LazyLock;

fn linear(code: f64) -> f64 {
    let c = code / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

// Precompute the linear intensity of each code and its rounding boundaries.
// The monotone transfer function lets us encode without a per-pixel power.
static VALUES: LazyLock<[f64; 256]> = LazyLock::new(|| std::array::from_fn(|i| linear(i as f64)));
static BOUNDARIES: LazyLock<[f64; 255]> =
    LazyLock::new(|| std::array::from_fn(|i| linear(i as f64 + 0.5)));

// Glow samples sRGB textures with a linear-light bilinear filter. Alpha is
// already linear. The channel values here are the stored (premultiplied)
// texture values, before the background image is drawn onto its matte.
pub fn bilinear(pixels: [[u8; 4]; 4], x: f32, y: f32) -> [u8; 4] {
    let (x, y) = (x as f64, y as f64);
    let weights = [(1. - x) * (1. - y), x * (1. - y), (1. - x) * y, x * y];
    let values = &*VALUES;
    let boundaries = &*BOUNDARIES;
    std::array::from_fn(|channel| {
        let mut sum = 0.;
        for (i, p) in pixels.iter().enumerate() {
            let code = p[channel] as usize;
            sum += weights[i]
                * if channel == 3 {
                    code as f64
                } else {
                    values[code]
                };
        }
        if channel == 3 {
            sum.round() as u8
        } else {
            boundaries.partition_point(|&b| b <= sum) as u8
        }
    })
}

#[inline]
pub fn composite(fg: [u8; 4], bg: [u8; 3]) -> [u8; 3] {
    match fg[3] {
        0 => return bg,
        255 => return [fg[0], fg[1], fg[2]],
        _ => {}
    }
    // Coverage is already linear, so only decode the color channels.
    let a = f64::from(fg[3]) / 255.0;
    let values = &*VALUES;
    let boundaries = &*BOUNDARIES;
    std::array::from_fn(|i| {
        let intensity = a * values[fg[i] as usize] + (1.0 - a) * values[bg[i] as usize];
        boundaries.partition_point(|&b| b <= intensity) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_preserve_exact_channels() {
        assert_eq!(composite([99, 8, 77, 0], [1, 21, 255]), [1, 21, 255]);
        assert_eq!(composite([99, 8, 77, 255], [1, 21, 255]), [99, 8, 77]);
    }

    #[test]
    fn half_coverage_blends_in_linear_light() {
        assert_eq!(composite([255, 0, 0, 128], [0, 255, 0]), [188, 187, 0]);
        assert_eq!(composite([10, 0, 4, 128], [0, 10, 8]), [5, 5, 6]);
    }

    #[test]
    fn background_filter_interpolates_rgb_and_alpha_separately() {
        let corners = [[0; 4], [255; 4], [255; 4], [0; 4]];
        assert_eq!(bilinear(corners, 0.5, 0.5), [188, 188, 188, 128]);
        assert_eq!(bilinear(corners, 1., 0.), [255; 4]);
    }

    #[test]
    fn all_srgb_codes_round_trip() {
        for c in 0..=255 {
            for a in [1, 64, 128, 192, 254] {
                assert_eq!(composite([c, c, c, a], [c; 3]), [c; 3]);
            }
        }
    }
}
