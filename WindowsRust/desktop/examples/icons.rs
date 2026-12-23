//! Encode the shared transparent brand artwork into platform icon sizes.
use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::FilterType,
};
use std::{fs::File, path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = image::open(root.join("branding/lickmydisk.png"))?;
    assert_eq!(source.width(), source.height());
    let mut frames = vec![];
    for n in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let icon = source.resize_exact(n, n, FilterType::Lanczos3).into_rgba8();
        frames.push(IcoFrame::as_png(&icon, n, n, ExtendedColorType::Rgba8)?);
        if n == 256 {
            icon.save(root.join("docs/images/icon.png"))?;
        }
    }
    IcoEncoder::new(File::create(root.join("WindowsRust/desktop/app.ico"))?)
        .encode_images(&frames)?;
    source
        .resize_exact(1024, 1024, FilterType::Lanczos3)
        .save(root.join("App/AppIcon.icon/Assets/lickmydisk.png"))?;
    Ok(())
}
