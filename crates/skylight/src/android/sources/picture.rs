//! Pictures through the `image` crate, and the file picker of Android.

use super::Pixels;
use crate::bridge;
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::io::Cursor;
use std::path::PathBuf;
use windows::core::{Error, Result};

/// Nothing to prepare here.
pub(super) fn ready(_: bool) {}

/// Android hands over a copy, as the file itself may be anywhere.
pub(super) fn ask(theme: bool) -> Result<PathBuf> {
    let path = bridge::ask("pick", if theme { "theme" } else { "picture" });
    if path.is_empty() { Err(Error::new("nothing was chosen")) } else { Ok(path.into()) }
}

/// No side of the result is longer than `side`.
pub(super) fn decode(bytes: &[u8], side: u32) -> Result<Pixels> {
    let mut decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?.into_decoder()?;
    // Phones save photos lying on their side, with a note to turn them.
    let turn = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(turn);
    if image.width().max(image.height()) > side {
        image = image.resize(side, side, image::imageops::FilterType::Triangle);
    }
    let image = image.into_rgba8();
    let size = image.dimensions();
    let mut pixels = image.into_raw();
    for p in pixels.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = p.map(u16::from);
        let part = |v: u16| (v * a / 255) as u8;
        *p = [part(b), part(g), part(r), a as u8];
    }
    Ok((pixels, size))
}
