//! Normalize only an already-selected, application-owned personal portrait.
//! The renderer never consumes local paths, raw photo metadata or external URLs.
use std::io::Cursor;
pub(crate) fn preview_pixels(data: &[u8]) -> Option<cu_ui_model::LocalPhoto> {
    if data.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mut d = png::Decoder::new(Cursor::new(data));
    d.set_limits(png::Limits {
        bytes: 8 * 1024 * 1024,
    });
    let mut r = d.read_info().ok()?;
    let info = r.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0
        || h == 0
        || w > 1024
        || h > 1024
        || info.bit_depth != png::BitDepth::Eight
        || info.animation_control.is_some()
    {
        return None;
    }
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return None,
    };
    let mut input = vec![0; r.output_buffer_size()];
    let frame = r.next_frame(&mut input).ok()?;
    if frame.buffer_size() != w * h * channels {
        return None;
    }
    let longest = w.max(h);
    let dw = (w * 96 / longest).clamp(1, w);
    let dh = (h * 96 / longest).clamp(1, h);
    let mut pix = Vec::with_capacity(dw * dh * 4);
    for y in 0..dh {
        for x in 0..dw {
            let i = ((y * h / dh) * w + x * w / dw) * channels;
            pix.extend_from_slice(&input[i..i + 3]);
            pix.push(if channels == 4 { input[i + 3] } else { 255 })
        }
    }
    cu_ui_model::LocalPhoto::from_rgba(dw as u16, dh as u16, &pix)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_synthetic_rgb_without_metadata_or_remote_data() {
        let mut bytes = Vec::new();
        {
            let mut e = png::Encoder::new(&mut bytes, 128, 32);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.add_text_chunk("Comment".into(), "private fixture string".into())
                .unwrap();
            let mut w = e.write_header().unwrap();
            w.write_image_data(&vec![137; 128 * 32 * 3]).unwrap();
        }
        let uri = preview_pixels(&bytes).unwrap().data_uri();
        assert!(uri.starts_with("data:image/bmp;base64,"));
        assert!(!uri.contains("private"));
        assert!(preview_pixels(&[0u8; 22]).is_none());
    }
}
