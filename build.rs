//! Compile the supplied VTFs into individually decompressible catalog entries.
#[allow(dead_code)]
#[path = "src/decode.rs"]
mod decode;

use flate2::{write::ZlibEncoder, Compression};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn compressed(out: &Path, file: &str, data: &[u8]) -> io::Result<String> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data)?;
    fs::write(out.join(file), encoder.finish()?)?;
    Ok(format!(
        r#"include_bytes!(concat!(env!("OUT_DIR"), "/{file}"))"#
    ))
}

// Only the oversized sprites need trimming. Compute the radius from the
// original canvas center, so off-center artwork retains its exact position.
fn crop_large(rgba: &[u8]) -> (Vec<u8>, u32) {
    const SIDE: usize = 2048;
    let mut radius = 32;
    for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if p[3] != 0 {
            for n in [i % SIDE, i / SIDE] {
                radius = radius.max(SIDE / 2 - n.min(SIDE - 1 - n));
            }
        }
    }
    let side = (radius * 2).next_power_of_two();
    let start = (SIDE - side) / 2;
    let mut crop = Vec::with_capacity(side * side * 4);
    for y in start..start + side {
        let i = (y * SIDE + start) * 4;
        crop.extend_from_slice(&rgba[i..i + side * 4]);
    }
    (crop, side as u32)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=icons/crosshair7.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("icons/crosshair7.ico")
            .set("ProductName", "RawCrosshairs")
            .set("FileDescription", "RawCrosshairs")
            .set("InternalName", "RawCrosshairs")
            .set("OriginalFilename", "RawCrosshairs.exe")
            .compile()?;
    }
    println!("cargo:rerun-if-changed=defaults");
    println!("cargo:rerun-if-changed=src/decode.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let mut files = Vec::new();
    for item in fs::read_dir("defaults")? {
        let path = item?.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("vtf"))
        {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or("Invalid VTF filename")?;
            files.push((name.to_owned(), path));
        }
    }
    files.sort_by_cached_key(|(name, _)| name.to_ascii_lowercase());
    if files.is_empty()
        || files
            .windows(2)
            .any(|p| p[0].0.eq_ignore_ascii_case(&p[1].0))
    {
        return Err("Missing default VTFs or duplicate crosshair names".into());
    }

    let mut catalog = String::from("static ENTRIES: &[Entry] = &[\n");
    for (i, (name, path)) in files.into_iter().enumerate() {
        let bytes = fs::read(&path)?;
        // The shared decoder checks the full frame and mip payload lengths
        // before extracting the first frame, including for animations.
        let (pixels, width, height) =
            decode::decode_frame(&bytes, 0).map_err(|why| format!("{}: {why}", path.display()))?;
        let frames = u16::from_le_bytes([bytes[24], bytes[25]]);
        let point = bytes[20] & 1 != 0;
        let hidden = name.eq_ignore_ascii_case("None");
        if width != height || !width.is_power_of_two() {
            return Err(format!("{name}: expected a square power-of-two VTF").into());
        }
        if hidden != pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
            return Err(format!("{name}: only None should have a transparent first frame").into());
        }
        let (pixels, side) = if width == 2048 {
            crop_large(&pixels)
        } else {
            (pixels, width)
        };
        let rgba = compressed(&out, &format!("preview-{i}.z"), &pixels)?;
        let (original, original_size) = if frames > 1 || hidden {
            (
                compressed(&out, &format!("original-{i}.z"), &bytes)?,
                bytes.len(),
            )
        } else {
            ("&[]".to_owned(), 0)
        };
        catalog.push_str(&format!(
            "    Entry {{ name: {name:?}, side: {side}, frames: {frames}, point: {point}, \
             rgba: {rgba}, original: {original}, original_size: {original_size} }},\n"
        ));
    }
    catalog.push_str("];\n");
    fs::write(out.join("catalog.rs"), catalog)?;
    Ok(())
}
