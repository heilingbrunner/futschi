//! Turns the camera's 160x120 thumbnails into upright pictures without their black bars.

/// A thumbnail as the camera gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawThumb {
    pub jpeg: Vec<u8>,
    /// EXIF orientation, 1 to 8.
    pub orientation: u8,
}

/// Upright RGBA pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decodes `thumb`, cuts the bars that pad a photo of `dims` to 4:3, and turns it upright.
pub fn decode(thumb: &RawThumb, dims: Option<(u32, u32)>) -> Option<Picture> {
    let out = rune_jpeg::decode_rgba8(&thumb.jpeg, rune_jpeg::DecodeLimits::default()).ok()?;
    let picture = Picture { width: out.info.width, height: out.info.height, rgba: out.pixels };
    Some(upright(crop(picture, dims), thumb.orientation))
}

fn crop(p: Picture, dims: Option<(u32, u32)>) -> Picture {
    let Some((w, h)) = dims.filter(|&(w, h)| w > 0 && h > 0) else { return p };
    let (pw, ph) = (p.width as f32, p.height as f32);
    let scale = (pw / w as f32).min(ph / h as f32);
    // Bars start mid-pixel and JPEG smears them, so take one more line off each padded side.
    let inner = |full: f32, content: f32| {
        if full - content < 1.0 { full as u32 } else { (content.floor() as u32).saturating_sub(2).max(1) }
    };
    let (cw, ch) = (inner(pw, w as f32 * scale), inner(ph, h as f32 * scale));
    if (cw, ch) == (p.width, p.height) {
        return p;
    }
    let (x, y) = ((p.width - cw) / 2, (p.height - ch) / 2);
    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    for row in y..y + ch {
        let at = ((row * p.width + x) * 4) as usize;
        rgba.extend_from_slice(&p.rgba[at..at + cw as usize * 4]);
    }
    Picture { width: cw, height: ch, rgba }
}

fn upright(p: Picture, orientation: u8) -> Picture {
    if !(2..=8).contains(&orientation) {
        return p;
    }
    let (w, h) = (p.width, p.height);
    let (nw, nh) = if orientation >= 5 { (h, w) } else { (w, h) };
    let mut rgba = Vec::with_capacity(p.rgba.len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let at = ((sy * w + sx) * 4) as usize;
            rgba.extend_from_slice(&p.rgba[at..at + 4]);
        }
    }
    Picture { width: nw, height: nh, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32) -> Picture {
        let rgba = (0..w * h).flat_map(|i| [i as u8, 0, 0, 255]).collect();
        Picture { width: w, height: h, rgba }
    }

    fn reds(p: &Picture) -> Vec<u8> {
        p.rgba.iter().step_by(4).copied().collect()
    }

    #[test]
    fn orientations_turn_the_right_way() {
        // 0 1 2
        // 3 4 5
        let turned = |o| {
            let p = upright(picture(3, 2), o);
            (p.width, reds(&p))
        };
        assert_eq!(turned(1), (3, vec![0, 1, 2, 3, 4, 5]));
        assert_eq!(turned(3), (3, vec![5, 4, 3, 2, 1, 0]));
        assert_eq!(turned(6), (2, vec![3, 0, 4, 1, 5, 2])); // clockwise
        assert_eq!(turned(8), (2, vec![2, 5, 1, 4, 0, 3])); // counter-clockwise
    }

    #[test]
    fn bars_go_and_full_frames_stay() {
        let p = crop(picture(160, 120), Some((6240, 4160)));
        assert_eq!((p.width, p.height), (160, 104));
        let p = crop(picture(160, 120), Some((4160, 4160)));
        assert_eq!((p.width, p.height), (118, 120));
        let p = crop(picture(160, 120), Some((4000, 3000)));
        assert_eq!((p.width, p.height), (160, 120));
    }
}
