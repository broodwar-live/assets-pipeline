use crate::palette::Palette;
use image::RgbaImage;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GrpError {
    #[error("data too short for header: need 6 bytes, got {0}")]
    HeaderTooShort(usize),

    #[error("data too short for frame headers: need {expected} bytes, got {actual}")]
    FrameHeadersTooShort { expected: usize, actual: usize },

    #[error("frame {index} data offset {offset} is out of bounds (file size: {file_size})")]
    FrameOffsetOutOfBounds {
        index: usize,
        offset: usize,
        file_size: usize,
    },

    #[error("frame {0}: scanline offset table truncated")]
    ScanlineTableTruncated(usize),

    #[error(
        "frame {frame}: scanline {scanline} RLE decode produced {produced} pixels, expected {expected}"
    )]
    ScanlineLengthMismatch {
        frame: usize,
        scanline: usize,
        produced: usize,
        expected: usize,
    },
}

/// Parsed GRP file header.
#[derive(Debug, Clone, Copy)]
pub struct GrpHeader {
    pub frame_count: u16,
    pub width: u16,
    pub height: u16,
}

/// A single frame's metadata within the GRP.
#[derive(Debug, Clone, Copy)]
pub struct FrameHeader {
    pub x_offset: u8,
    pub y_offset: u8,
    pub width: u8,
    pub height: u8,
    pub data_offset: u32,
}

/// A decoded GRP sprite file.
pub struct Grp {
    pub header: GrpHeader,
    pub frames: Vec<FrameHeader>,
    data: Vec<u8>,
}

impl Grp {
    pub fn parse(data: Vec<u8>) -> Result<Self, GrpError> {
        if data.len() < 6 {
            return Err(GrpError::HeaderTooShort(data.len()));
        }

        let header = GrpHeader {
            frame_count: u16::from_le_bytes([data[0], data[1]]),
            width: u16::from_le_bytes([data[2], data[3]]),
            height: u16::from_le_bytes([data[4], data[5]]),
        };

        let frames_end = 6 + (header.frame_count as usize) * 8;
        if data.len() < frames_end {
            return Err(GrpError::FrameHeadersTooShort {
                expected: frames_end,
                actual: data.len(),
            });
        }

        let mut frames = Vec::with_capacity(header.frame_count as usize);
        for i in 0..header.frame_count as usize {
            let off = 6 + i * 8;
            let frame = FrameHeader {
                x_offset: data[off],
                y_offset: data[off + 1],
                width: data[off + 2],
                height: data[off + 3],
                data_offset: u32::from_le_bytes([
                    data[off + 4],
                    data[off + 5],
                    data[off + 6],
                    data[off + 7],
                ]),
            };

            if frame.data_offset as usize >= data.len() {
                return Err(GrpError::FrameOffsetOutOfBounds {
                    index: i,
                    offset: frame.data_offset as usize,
                    file_size: data.len(),
                });
            }

            frames.push(frame);
        }

        Ok(Self {
            header,
            frames,
            data,
        })
    }

    /// Decode a single frame to an RGBA image using the given palette.
    ///
    /// The image dimensions match the GRP canvas size (header.width × header.height).
    /// The frame is composited at its (x_offset, y_offset) within the canvas.
    pub fn decode_frame(
        &self,
        frame_index: usize,
        palette: &Palette,
    ) -> Result<RgbaImage, GrpError> {
        let canvas_w = self.header.width as u32;
        let canvas_h = self.header.height as u32;
        let mut img = RgbaImage::new(canvas_w, canvas_h);

        let frame = &self.frames[frame_index];
        if frame.width == 0 || frame.height == 0 {
            return Ok(img); // empty frame
        }

        let data_start = frame.data_offset as usize;
        let line_table_size = frame.height as usize * 2;

        if data_start + line_table_size > self.data.len() {
            return Err(GrpError::ScanlineTableTruncated(frame_index));
        }

        for row in 0..frame.height as usize {
            let line_offset_raw = u16::from_le_bytes([
                self.data[data_start + row * 2],
                self.data[data_start + row * 2 + 1],
            ]) as usize;

            let scanline_start = data_start + line_offset_raw;
            let pixels =
                self.decode_rle_scanline(scanline_start, frame.width as usize, frame_index, row)?;

            let canvas_y = frame.y_offset as u32 + row as u32;
            if canvas_y >= canvas_h {
                break;
            }

            for (col, &palette_index) in pixels.iter().enumerate() {
                let canvas_x = frame.x_offset as u32 + col as u32;
                if canvas_x < canvas_w {
                    img.put_pixel(canvas_x, canvas_y, image::Rgba(palette.rgba(palette_index)));
                }
            }
        }

        Ok(img)
    }

    /// Decode all frames in this GRP.
    pub fn decode_all_frames(&self, palette: &Palette) -> Result<Vec<RgbaImage>, GrpError> {
        (0..self.frames.len())
            .map(|i| self.decode_frame(i, palette))
            .collect()
    }

    fn decode_rle_scanline(
        &self,
        start: usize,
        expected_width: usize,
        frame_index: usize,
        scanline_index: usize,
    ) -> Result<Vec<u8>, GrpError> {
        let mut pixels = Vec::with_capacity(expected_width);
        let mut pos = start;

        while pixels.len() < expected_width {
            if pos >= self.data.len() {
                break;
            }

            let cmd = self.data[pos];
            pos += 1;

            if cmd & 0x80 != 0 {
                // Transparency run: emit (cmd & 0x7F) transparent pixels (index 0)
                let count = (cmd & 0x7F) as usize;
                pixels.extend(std::iter::repeat_n(0u8, count));
            } else if cmd & 0x40 != 0 {
                // Repeat run: next byte repeated (cmd & 0x3F) times
                let count = (cmd & 0x3F) as usize;
                if pos < self.data.len() {
                    let value = self.data[pos];
                    pos += 1;
                    pixels.extend(std::iter::repeat_n(value, count));
                }
            } else {
                // Literal run: next (cmd & 0x3F) bytes are palette indices
                let count = (cmd & 0x3F) as usize;
                if count == 0 {
                    continue; // no-op
                }
                let end = (pos + count).min(self.data.len());
                pixels.extend_from_slice(&self.data[pos..end]);
                pos = end;
            }
        }

        // Truncate to expected width (some encoders overshoot slightly)
        pixels.truncate(expected_width);

        if pixels.len() != expected_width {
            return Err(GrpError::ScanlineLengthMismatch {
                frame: frame_index,
                scanline: scanline_index,
                produced: pixels.len(),
                expected: expected_width,
            });
        }

        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_minimal_grp(frame_width: u8, frame_height: u8, rle_data: &[u8]) -> Vec<u8> {
        let canvas_w: u16 = frame_width as u16;
        let canvas_h: u16 = frame_height as u16;
        let frame_count: u16 = 1;

        let mut data = Vec::new();
        // File header
        data.extend_from_slice(&frame_count.to_le_bytes());
        data.extend_from_slice(&canvas_w.to_le_bytes());
        data.extend_from_slice(&canvas_h.to_le_bytes());

        // Frame header (offset 6)
        let data_offset: u32 = 14; // 6 (header) + 8 (one frame header)
        data.push(0); // x_offset
        data.push(0); // y_offset
        data.push(frame_width);
        data.push(frame_height);
        data.extend_from_slice(&data_offset.to_le_bytes());

        // Line offset table: each row's offset relative to data_offset
        let table_size = frame_height as u16 * 2;
        for row in 0..frame_height as u16 {
            // Point each line to after the table + row * rle_row_size
            // For simplicity, we'll compute actual offsets
            let rle_row_size = rle_data.len() / frame_height as usize;
            let offset = table_size + (row as usize * rle_row_size) as u16;
            data.extend_from_slice(&offset.to_le_bytes());
        }

        // RLE data
        data.extend_from_slice(rle_data);

        data
    }

    #[test]
    fn test_parse_header() {
        // 1 frame, 16x16 canvas, empty frame (0-size)
        let grp = make_minimal_grp(4, 1, &[0x84]); // 4 transparent pixels
        let parsed = Grp::parse(grp).unwrap();
        assert_eq!(parsed.header.frame_count, 1);
        assert_eq!(parsed.header.width, 4);
        assert_eq!(parsed.header.height, 1);
    }

    #[test]
    fn test_decode_transparency_run() {
        let grp_data = make_minimal_grp(4, 1, &[0x84]); // 0x84 = transparent, count = 4
        let grp = Grp::parse(grp_data).unwrap();
        let palette = Palette::from_wpe(&[0u8; 1024]).unwrap();
        let img = grp.decode_frame(0, &palette).unwrap();

        // All pixels should be transparent
        for x in 0..4 {
            assert_eq!(img.get_pixel(x, 0).0[3], 0);
        }
    }

    #[test]
    fn test_decode_literal_run() {
        // 0x03 = literal run, 3 pixels, followed by 3 palette indices, then 1 transparent
        let grp_data = make_minimal_grp(4, 1, &[0x03, 1, 2, 3, 0x81]);
        let grp = Grp::parse(grp_data).unwrap();

        let mut wpe = vec![0u8; 1024];
        // color 1 = red, 2 = green, 3 = blue
        wpe[4] = 255;
        wpe[9] = 255;
        wpe[14] = 255;

        let palette = Palette::from_wpe(&wpe).unwrap();
        let img = grp.decode_frame(0, &palette).unwrap();

        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
        assert_eq!(img.get_pixel(1, 0).0, [0, 255, 0, 255]);
        assert_eq!(img.get_pixel(2, 0).0, [0, 0, 255, 255]);
        assert_eq!(img.get_pixel(3, 0).0[3], 0); // transparent
    }

    #[test]
    fn test_decode_repeat_run() {
        // 0x44 = repeat run, count=4, value follows. Palette index 5 repeated 4 times.
        let grp_data = make_minimal_grp(4, 1, &[0x44, 5]);
        let grp = Grp::parse(grp_data).unwrap();

        let mut wpe = vec![0u8; 1024];
        wpe[20] = 128;
        wpe[21] = 64;
        wpe[22] = 32;

        let palette = Palette::from_wpe(&wpe).unwrap();
        let img = grp.decode_frame(0, &palette).unwrap();

        for x in 0..4 {
            assert_eq!(img.get_pixel(x, 0).0, [128, 64, 32, 255]);
        }
    }

    #[test]
    fn test_parse_too_short() {
        assert!(Grp::parse(vec![0; 4]).is_err());
    }
}
