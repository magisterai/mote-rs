use crate::{
    layout::PositionedImage,
    media::{RasterImage, sampling},
};
use tiny_skia::{FillRule, PathBuilder, Pixmap, Transform};

pub(super) fn paint(
    pixels: &mut Pixmap,
    image: &PositionedImage,
    scale: f64,
    clip: Option<&tiny_skia::Mask>,
) {
    if !image.contours.is_empty() {
        return paint_cut(pixels, image, scale, clip);
    }
    if image.rotation != 0.0 {
        return paint_turned(pixels, image, scale, clip);
    }
    let raster = &image.image.raster;
    let left = (image.bounds[0] * scale).round() as i64;
    let top = (image.bounds[1] * scale).round() as i64;
    let right = ((image.bounds[0] + image.bounds[2]) * scale).round() as i64;
    let bottom = ((image.bounds[1] + image.bounds[3]) * scale).round() as i64;
    if right <= left || bottom <= top {
        return;
    }
    let clip_left = (image.clip[0] * scale).round() as i64;
    let clip_top = (image.clip[1] * scale).round() as i64;
    let clip_right = ((image.clip[0] + image.clip[2]) * scale).round() as i64;
    let clip_bottom = ((image.clip[1] + image.clip[3]) * scale).round() as i64;
    let start_column = left.max(clip_left).max(0);
    let end_column = right.min(clip_right).min(i64::from(pixels.width()));
    let start_row = top.max(clip_top).max(0);
    let end_row = bottom.min(clip_bottom).min(i64::from(pixels.height()));
    let horizontal_scale = f64::from(raster.width) / (right - left) as f64;
    let vertical_scale = f64::from(raster.height) / (bottom - top) as f64;
    let horizontal: Vec<_> = (start_column..end_column)
        .map(|column| {
            sampling::weights(
                ((column - left) as f64 + 0.5) * horizontal_scale - 0.5,
                horizontal_scale,
                0,
                raster.width,
            )
        })
        .collect();
    let width = pixels.width() as usize;
    for row in start_row..end_row {
        let vertical = sampling::weights(
            ((row - top) as f64 + 0.5) * vertical_scale - 0.5,
            vertical_scale,
            0,
            raster.height,
        );
        for (column, contributions) in (start_column..end_column).zip(&horizontal) {
            let sampled = sampling::sample(raster, contributions, &vertical);
            let offset = (row as usize * width + column as usize) * 4;
            if clip.is_some_and(|mask| mask.data()[offset / 4] == 0) {
                continue;
            }
            blend(&mut pixels.data_mut()[offset..offset + 4], sampled);
        }
    }
}

/// The picture is painted by itself and laid upon the page through its outline,
/// so that the edge of that is as smooth as the edge of a shape.
fn paint_cut(
    pixels: &mut Pixmap,
    image: &PositionedImage,
    scale: f64,
    clip: Option<&tiny_skia::Mask>,
) {
    let (width, height) = (pixels.width(), pixels.height());
    let (Some(mut layer), Some(mut mask)) = (
        Pixmap::new(width, height),
        tiny_skia::Mask::new(width, height),
    ) else {
        return;
    };
    let mut outline = PathBuilder::new();
    for contour in &image.contours {
        for (index, point) in contour.iter().enumerate() {
            let [x, y] = point.map(|value| (value * scale) as f32);
            if index == 0 {
                outline.move_to(x, y);
            } else {
                outline.line_to(x, y);
            }
        }
        outline.close();
    }
    let Some(outline) = outline.finish() else {
        return;
    };
    mask.fill_path(&outline, FillRule::EvenOdd, true, Transform::identity());
    let whole = PositionedImage {
        contours: Vec::new(),
        ..image.clone()
    };
    paint(&mut layer, &whole, scale, clip);
    let paint = tiny_skia::PixmapPaint::default();
    let place = Transform::identity();
    pixels.draw_pixmap(0, 0, layer.as_ref(), &paint, place, Some(&mask));
}

/// Each pixel of the page is traced back to the image, which is turned within
/// its upright clip. An edge of the image covers a pixel by its distance.
fn paint_turned(
    pixels: &mut Pixmap,
    image: &PositionedImage,
    scale: f64,
    clip: Option<&tiny_skia::Mask>,
) {
    let raster = &image.image.raster;
    let [left, top, width, height] = image.bounds.map(|value| value * scale);
    let center = [left + width / 2.0, top + height / 2.0];
    let horizontal_scale = f64::from(raster.width) / width;
    let vertical_scale = f64::from(raster.height) / height;
    let (sine, cosine) = image.rotation.to_radians().sin_cos();
    let edge = |value: f64, limit: u32| (value * scale).round().clamp(0.0, f64::from(limit)) as u32;
    let columns =
        edge(image.clip[0], pixels.width())..edge(image.clip[0] + image.clip[2], pixels.width());
    let rows =
        edge(image.clip[1], pixels.height())..edge(image.clip[1] + image.clip[3], pixels.height());
    for row in rows {
        for column in columns.clone() {
            let offset = (row as usize * pixels.width() as usize + column as usize) * 4;
            if clip.is_some_and(|mask| mask.data()[offset / 4] == 0) {
                continue;
            }
            let horizontal = f64::from(column) + 0.5 - center[0];
            let vertical = f64::from(row) + 0.5 - center[1];
            let across = horizontal * cosine + vertical * sine;
            let down = vertical * cosine - horizontal * sine;
            let covered = |distance: f64| (distance + 0.5).clamp(0.0, 1.0);
            let coverage = covered(width / 2.0 - across.abs()) * covered(height / 2.0 - down.abs());
            if coverage == 0.0 {
                continue;
            }
            let position = |distance: f64, extent: f64, scale: f64, limit: u32| {
                ((distance + extent / 2.0) * scale).clamp(0.5, f64::from(limit) - 0.5) - 0.5
            };
            let sampled = sampling::sample(
                raster,
                &sampling::weights(
                    position(across, width, horizontal_scale, raster.width),
                    horizontal_scale,
                    0,
                    raster.width,
                ),
                &sampling::weights(
                    position(down, height, vertical_scale, raster.height),
                    vertical_scale,
                    0,
                    raster.height,
                ),
            );
            blend(
                &mut pixels.data_mut()[offset..offset + 4],
                sampled.map(|channel| (f64::from(channel) * coverage).round() as u16),
            );
        }
    }
}

fn blend(pixel: &mut [u8], sampled: [u16; 4]) {
    for channel in 0..4 {
        pixel[channel] = ((u32::from(sampled[channel])
            + (65535 - u32::from(sampled[3])) * u32::from(pixel[channel]) / 255)
            .min(65535)
            >> 8) as u8;
    }
}

/// Lays a picture whose pixels are those of the page upon it.
pub(super) fn lay(
    pixels: &mut Pixmap,
    picture: &RasterImage,
    [left, top]: [i32; 2],
    clip: Option<&tiny_skia::Mask>,
) {
    let Some(mut layer) = Pixmap::new(picture.width, picture.height) else {
        return;
    };
    for (target, pixel) in layer
        .pixels_mut()
        .iter_mut()
        .zip(picture.pixels.as_chunks::<4>().0)
    {
        *target =
            tiny_skia::ColorU8::from_rgba(pixel[0], pixel[1], pixel[2], pixel[3]).premultiply();
    }
    let paint = tiny_skia::PixmapPaint::default();
    let place = tiny_skia::Transform::identity();
    pixels.draw_pixmap(left, top, layer.as_ref(), &paint, place, clip);
}
