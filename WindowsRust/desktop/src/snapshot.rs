//! Render documentation from the demo view using the application's own compositor.
use super::*;
use ::image::{ImageEncoder, codecs::png::PngEncoder};
use std::fs::OpenOptions;

pub struct Export {
    pub page: Page,
    pub path: PathBuf,
    pub attempts: u8,
}
pub fn options() -> Option<Export> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if !args.first().is_some_and(|s| s == "--demo")
        || !args.get(1).is_some_and(|s| s == "--snapshot")
    {
        return None;
    }
    let page = match args.get(2).and_then(|s| s.to_str()) {
        Some("overview") => Page::Overview,
        Some("projects") => Page::Category(Kind::Project),
        Some("map") => Page::Map,
        Some("timeline") => Page::Timeline,
        Some("preview") => Page::Preview,
        _ => std::process::exit(2),
    };
    let path = PathBuf::from(args.get(3).unwrap_or_else(|| std::process::exit(2)));
    if args.len() != 4
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        std::process::exit(2)
    }
    Some(Export {
        page,
        path,
        attempts: 0,
    })
}
pub fn save(path: &Path, frame: window::Screenshot) -> Result<(), ::image::ImageError> {
    let file = OpenOptions::new().create_new(true).write(true).open(path)?;
    PngEncoder::new(file).write_image(
        &frame.rgba,
        frame.size.width,
        frame.size.height,
        ::image::ExtendedColorType::Rgba8,
    )
}
