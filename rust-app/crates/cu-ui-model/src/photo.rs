//! A small owner-selected photo can enter the renderer only as decoded RGBA
//! pixels. No file paths, source bytes/EXIF or remote URLs are accepted.
#[derive(Clone)]
pub struct LocalPhoto {
    w: u16,
    h: u16,
    rgba: Vec<u8>,
}
impl std::fmt::Debug for LocalPhoto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalPhoto")
            .field("size", &(self.w, self.h))
            .finish_non_exhaustive()
    }
}
impl LocalPhoto {
    pub fn from_rgba(w: u16, h: u16, rgba: &[u8]) -> Option<Self> {
        if !(1..=96).contains(&w)
            || !(1..=96).contains(&h)
            || rgba.len() != usize::from(w) * usize::from(h) * 4
        {
            return None;
        }
        Some(Self {
            w,
            h,
            rgba: rgba.to_owned(),
        })
    }
    pub fn data_uri(&self) -> String {
        let (w, h) = (usize::from(self.w), usize::from(self.h));
        let stride = (3 * w + 3) & !3;
        let n = stride * h;
        let mut b = Vec::with_capacity(54 + n);
        b.extend(b"BM");
        b.extend(((54 + n) as u32).to_le_bytes());
        b.extend([0; 4]);
        b.extend(54u32.to_le_bytes());
        b.extend(40u32.to_le_bytes());
        b.extend((w as i32).to_le_bytes());
        b.extend((h as i32).to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(24u16.to_le_bytes());
        b.extend([0; 4]);
        b.extend((n as u32).to_le_bytes());
        b.extend([0; 16]);
        for y in (0..h).rev() {
            for x in 0..w {
                let i = (w * y + x) * 4;
                let a = u16::from(self.rgba[i + 3]);
                for off in [2, 1, 0] {
                    b.push(((u16::from(self.rgba[i + off]) * a + 127) / 255) as u8);
                }
            }
            b.extend(std::iter::repeat_n(0, stride - w * 3));
        }
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::from("data:image/bmp;base64,");
        for chunk in b.chunks(3) {
            let v = (u32::from(chunk[0]) << 16)
                | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
                | u32::from(*chunk.get(2).unwrap_or(&0));
            for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
                out.push(if i <= chunk.len() {
                    alphabet[((v >> shift) & 63) as usize] as char
                } else {
                    '='
                });
            }
        }
        out
    }
}
