//! The few bytes of EXIF and RAF structure the browser needs.

/// Orientation and embedded thumbnail from an EXIF block (with or without its APP1 header).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Exif<'a> {
    /// EXIF orientation, 1 to 8.
    pub orientation: Option<u8>,
    pub thumbnail: Option<&'a [u8]>,
}

struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}

impl Tiff<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        let b = self.data.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    }

    fn u32(&self, at: usize) -> Option<usize> {
        let b = self.data.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.little { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize)
    }

    /// Offset of the value field of `tag` in the directory at `ifd`.
    fn value(&self, ifd: usize, tag: u16) -> Option<usize> {
        (0..self.u16(ifd)? as usize)
            .map(|i| ifd + 2 + i * 12)
            .find(|&entry| self.u16(entry) == Some(tag))
            .map(|entry| entry + 8)
    }

    fn next(&self, ifd: usize) -> Option<usize> {
        self.u32(ifd + 2 + self.u16(ifd)? as usize * 12).filter(|&n| n != 0)
    }
}

pub fn parse(block: &[u8]) -> Exif<'_> {
    let start = block.windows(4).take(4096).position(|w| w == b"II*\0" || w == b"MM\0*");
    let Some(start) = start else { return Exif::default() };
    let data = &block[start..];
    let tiff = Tiff { data, little: data[0] == b'I' };
    let Some(first) = tiff.u32(4) else { return Exif::default() };
    let orientation = tiff
        .value(first, 0x0112)
        .and_then(|at| tiff.u16(at))
        .and_then(|o| u8::try_from(o).ok())
        .filter(|o| (1..=8).contains(o));
    let thumbnail = tiff.next(first).and_then(|ifd| {
        let at = tiff.u32(tiff.value(ifd, 0x0201)?)?;
        let len = tiff.u32(tiff.value(ifd, 0x0202)?)?;
        data.get(at..at.checked_add(len)?).filter(|t| t.starts_with(&[0xff, 0xd8]))
    });
    Exif { orientation, thumbnail }
}

/// The full-size JPEG Fujifilm embeds in every RAF.
pub fn raf_jpeg(raf: &[u8]) -> Option<&[u8]> {
    if !raf.starts_with(b"FUJIFILMCCD-RAW") {
        return None;
    }
    let be = |at: usize| Some(u32::from_be_bytes(raf.get(at..at + 4)?.try_into().ok()?) as usize);
    let (at, len) = (be(84)?, be(88)?);
    raf.get(at..at.checked_add(len)?).filter(|j| j.starts_with(&[0xff, 0xd8]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(orientation: u16, thumb: &[u8]) -> Vec<u8> {
        let mut b = b"\xff\xe1\0\0Exif\0\0II*\0".to_vec();
        let w16 = |b: &mut Vec<u8>, v: u16| b.extend(v.to_le_bytes());
        let w32 = |b: &mut Vec<u8>, v: u32| b.extend(v.to_le_bytes());
        w32(&mut b, 8);
        w16(&mut b, 1); // IFD0 at 8: one entry, then IFD1 at 26
        for v in [0x0112, 3] {
            w16(&mut b, v);
        }
        w32(&mut b, 1);
        w16(&mut b, orientation);
        w16(&mut b, 0);
        w32(&mut b, 26);
        w16(&mut b, 2); // IFD1: thumbnail offset and length; data at 56
        for (tag, value) in [(0x0201, 56), (0x0202, thumb.len() as u32)] {
            for v in [tag, 4] {
                w16(&mut b, v);
            }
            w32(&mut b, 1);
            w32(&mut b, value);
        }
        w32(&mut b, 0);
        b.extend(thumb);
        b
    }

    #[test]
    fn reads_orientation_and_thumbnail() {
        let thumb = [0xff, 0xd8, 1, 2, 3];
        let b = block(8, &thumb);
        assert_eq!(parse(&b), Exif { orientation: Some(8), thumbnail: Some(&thumb) });
    }

    #[test]
    fn damaged_blocks_never_panic() {
        let b = block(6, &[0xff, 0xd8, 9]);
        for n in 0..b.len() {
            parse(&b[..n]);
        }
        for i in 0..b.len() {
            let mut c = b.clone();
            c[i] = 0xff;
            parse(&c);
        }
        assert_eq!(parse(b"nothing here"), Exif::default());
    }

    #[test]
    fn finds_the_jpeg_inside_a_raf() {
        let mut raf = b"FUJIFILMCCD-RAW ".to_vec();
        raf.resize(148, 0);
        raf[84..88].copy_from_slice(&148u32.to_be_bytes());
        raf[88..92].copy_from_slice(&4u32.to_be_bytes());
        raf.extend([0xff, 0xd8, 0xff, 0xd9, 7, 7]);
        assert_eq!(raf_jpeg(&raf), Some(&[0xff, 0xd8, 0xff, 0xd9][..]));
        assert_eq!(raf_jpeg(&raf[..150]), None);
        assert_eq!(raf_jpeg(b"other"), None);
    }
}
