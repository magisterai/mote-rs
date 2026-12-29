use super::{Objects, compress, rounded};
use crate::{layout::PositionedImage, render::RenderError};
use pdf_writer::{Content, Filter, Name, Pdf, Rect, Ref};

pub(super) fn write(
    image: &PositionedImage,
    document: &mut Pdf,
    objects: &mut Objects,
) -> Result<Ref, RenderError> {
    let raster = &image.image.raster;
    let reference = objects.allocate();
    if let Some((bytes, components)) = &image.image.jpeg {
        let mut stream = document.image_xobject(reference, bytes);
        stream
            .width(raster.width as i32)
            .height(raster.height as i32)
            .bits_per_component(8)
            .filter(Filter::DctDecode);
        match components {
            1 => {
                stream.color_space().device_gray();
            }
            4 => {
                stream.color_space().device_cmyk();
                stream.decode([1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
            }
            _ => {
                stream.color_space().device_rgb();
            }
        }
        return Ok(reference);
    }
    let mut colors = Vec::with_capacity(raster.width as usize * raster.height as usize * 3);
    let mut alpha = Vec::with_capacity(raster.width as usize * raster.height as usize);
    for pixel in raster.pixels.as_chunks::<4>().0 {
        colors.extend_from_slice(&pixel[..3]);
        alpha.push(pixel[3]);
    }
    let mask = if alpha.iter().any(|value| *value != 255) {
        let mask = objects.allocate();
        let compressed = compress(&alpha)?;
        let mut stream = document.image_xobject(mask, &compressed);
        stream
            .width(raster.width as i32)
            .height(raster.height as i32)
            .bits_per_component(8)
            .filter(Filter::FlateDecode);
        stream.color_space().device_gray();
        Some(mask)
    } else {
        None
    };
    let compressed = compress(&colors)?;
    let mut stream = document.image_xobject(reference, &compressed);
    stream
        .width(raster.width as i32)
        .height(raster.height as i32)
        .bits_per_component(8)
        .filter(Filter::FlateDecode);
    stream.color_space().device_rgb();
    if let Some(mask) = mask {
        stream.s_mask(mask);
    }
    Ok(reference)
}
pub(super) fn paint(image: &PositionedImage, content: &mut Content, name: &str, page_height: f64) {
    let [left, top, width, height] = image.bounds;
    let [clip_left, clip_top, clip_width, clip_height] = image.clip;
    let (sine, cosine) = image.rotation.to_radians().sin_cos();
    // The unit square of the image is given its size, is turned about its
    // centre, and is moved to its place.
    let axes = [
        width * cosine,
        -width * sine,
        height * sine,
        height * cosine,
    ];
    let center = [left + width / 2.0, page_height - top - height / 2.0];
    content
        .save_state()
        .rect(
            rounded(clip_left),
            rounded(page_height - clip_top),
            rounded(clip_width),
            -rounded(clip_height),
        )
        .clip_nonzero()
        .end_path();
    for contour in &image.contours {
        for (index, [x, y]) in contour.iter().enumerate() {
            let (x, y) = (rounded(*x), rounded(page_height - y));
            if index == 0 {
                content.move_to(x, y);
            } else {
                content.line_to(x, y);
            }
        }
        content.close_path();
    }
    if !image.contours.is_empty() {
        content.clip_even_odd().end_path();
    }
    content
        .transform(if image.rotation == 0.0 {
            [
                rounded(width),
                0.0,
                0.0,
                rounded(height),
                rounded(left),
                rounded(page_height - top - height),
            ]
        } else {
            [
                rounded(axes[0]),
                rounded(axes[1]),
                rounded(axes[2]),
                rounded(axes[3]),
                rounded(center[0] - (axes[0] + axes[2]) / 2.0),
                rounded(center[1] - (axes[1] + axes[3]) / 2.0),
            ]
        })
        .x_object(Name(name.as_bytes()))
        .restore_state();
}
pub(super) fn annotation_bounds(
    image: &PositionedImage,
    page_height: f64,
    rotations: &[(f64, [f64; 2])],
) -> Rect {
    let [left, top, width, height] = image.clip;
    let mut corners = [
        [left, top],
        [left + width, top],
        [left, top + height],
        [left + width, top + height],
    ];
    for (degrees, center) in rotations.iter().rev() {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        for point in &mut corners {
            let horizontal = point[0] - center[0];
            let vertical = point[1] - center[1];
            *point = [
                center[0] + horizontal * cosine - vertical * sine,
                center[1] + horizontal * sine + vertical * cosine,
            ];
        }
    }
    let minimum = |axis: usize| {
        corners
            .iter()
            .map(|point| point[axis])
            .fold(f64::INFINITY, f64::min)
    };
    let maximum = |axis: usize| {
        corners
            .iter()
            .map(|point| point[axis])
            .fold(f64::NEG_INFINITY, f64::max)
    };
    Rect::new(
        rounded(minimum(0)),
        rounded(page_height - maximum(1)),
        rounded(maximum(0)),
        rounded(page_height - minimum(1)),
    )
}
