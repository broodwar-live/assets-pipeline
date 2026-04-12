use thiserror::Error;

/// A 256-color RGB palette loaded from a .wpe or .pcx file.
///
/// WPE format: 256 entries × 4 bytes (R, G, B, padding) = 1024 bytes.
/// PCX format: 256 entries × 3 bytes (R, G, B) at end of file, preceded by 0x0C marker.
#[derive(Clone, Debug)]
pub struct Palette {
    pub colors: [[u8; 3]; 256],
}

#[derive(Debug, Error)]
pub enum PaletteError {
    #[error("invalid WPE size: expected 1024 bytes, got {0}")]
    InvalidSize(usize),
    #[error("PCX file too small to contain a 256-color palette (size: {0})")]
    PcxTooSmall(usize),
    #[error("PCX file missing palette marker byte (expected 0x0C at offset {0}, got 0x{1:02X})")]
    PcxMissingMarker(usize, u8),
}

const WPE_SIZE: usize = 256 * 4;

/// Size of a 256-color PCX palette: 1 marker byte + 256 × 3 RGB bytes.
const PCX_PALETTE_SIZE: usize = 1 + 256 * 3;

impl Palette {
    pub fn from_wpe(data: &[u8]) -> Result<Self, PaletteError> {
        if data.len() != WPE_SIZE {
            return Err(PaletteError::InvalidSize(data.len()));
        }

        let mut colors = [[0u8; 3]; 256];
        for (i, color) in colors.iter_mut().enumerate() {
            let offset = i * 4;
            color[0] = data[offset]; // R
            color[1] = data[offset + 1]; // G
            color[2] = data[offset + 2]; // B
            // data[offset + 3] is padding, ignored
        }

        Ok(Self { colors })
    }

    /// Load a palette from the tail of a PCX file.
    ///
    /// In the 256-color PCX format, the last 769 bytes are:
    /// `0x0C` marker + 256 × (R, G, B).
    ///
    /// This is how BW stores the unit palette in `game\tunit.pcx`.
    pub fn from_pcx(data: &[u8]) -> Result<Self, PaletteError> {
        if data.len() < PCX_PALETTE_SIZE {
            return Err(PaletteError::PcxTooSmall(data.len()));
        }

        let marker_offset = data.len() - PCX_PALETTE_SIZE;
        let marker = data[marker_offset];
        if marker != 0x0C {
            return Err(PaletteError::PcxMissingMarker(marker_offset, marker));
        }

        let palette_data = &data[marker_offset + 1..];
        let mut colors = [[0u8; 3]; 256];
        for (i, color) in colors.iter_mut().enumerate() {
            let offset = i * 3;
            color[0] = palette_data[offset]; // R
            color[1] = palette_data[offset + 1]; // G
            color[2] = palette_data[offset + 2]; // B
        }

        Ok(Self { colors })
    }

    /// Look up a palette index and return RGBA. Index 0 is transparent.
    pub fn rgba(&self, index: u8) -> [u8; 4] {
        if index == 0 {
            [0, 0, 0, 0]
        } else {
            let [r, g, b] = self.colors[index as usize];
            [r, g, b, 255]
        }
    }

    /// Apply player color remapping: replace palette indices 8-15 with
    /// the 8-shade gradient for the given player color.
    pub fn with_player_color(&self, color: PlayerColor) -> Self {
        let mut result = self.clone();
        let shades = color.shades();
        for (i, shade) in shades.iter().enumerate() {
            result.colors[8 + i] = *shade;
        }
        result
    }
}

/// StarCraft: Brood War player colors.
///
/// Palette indices 8-15 are "team color" slots — the game engine remaps
/// them at runtime to an 8-shade gradient (dark → light) of the player's
/// chosen color. These are the 8 standard multiplayer colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerColor {
    Red,
    Blue,
    Teal,
    Purple,
    Orange,
    Brown,
    White,
    Yellow,
}

impl PlayerColor {
    /// The 8 RGB shades for this player color (indices 8-15, dark → light).
    ///
    /// Values sourced from BW's hardcoded player color table (matching BWAPI
    /// and community-verified palette dumps).
    pub fn shades(&self) -> [[u8; 3]; 8] {
        match self {
            PlayerColor::Red => [
                [111, 0, 0],
                [131, 0, 0],
                [151, 0, 0],
                [171, 0, 0],
                [191, 0, 0],
                [211, 0, 0],
                [231, 0, 0],
                [255, 0, 0],
            ],
            PlayerColor::Blue => [
                [0, 0, 111],
                [0, 0, 135],
                [0, 0, 159],
                [0, 0, 183],
                [0, 0, 203],
                [0, 0, 219],
                [16, 16, 235],
                [44, 44, 255],
            ],
            PlayerColor::Teal => [
                [0, 75, 75],
                [0, 95, 95],
                [0, 115, 115],
                [0, 135, 135],
                [0, 155, 155],
                [0, 175, 175],
                [0, 195, 195],
                [0, 215, 215],
            ],
            PlayerColor::Purple => [
                [75, 0, 111],
                [91, 0, 131],
                [107, 0, 151],
                [123, 0, 171],
                [139, 0, 191],
                [155, 0, 211],
                [171, 0, 231],
                [191, 0, 255],
            ],
            PlayerColor::Orange => [
                [111, 55, 0],
                [131, 67, 0],
                [151, 79, 0],
                [175, 95, 0],
                [195, 111, 0],
                [215, 127, 0],
                [235, 147, 0],
                [255, 167, 0],
            ],
            PlayerColor::Brown => [
                [55, 31, 11],
                [71, 43, 15],
                [87, 55, 19],
                [103, 67, 23],
                [119, 79, 27],
                [139, 95, 35],
                [159, 111, 43],
                [179, 127, 51],
            ],
            PlayerColor::White => [
                [111, 111, 111],
                [131, 131, 131],
                [151, 151, 151],
                [171, 171, 171],
                [191, 191, 191],
                [211, 211, 211],
                [231, 231, 231],
                [255, 255, 255],
            ],
            PlayerColor::Yellow => [
                [111, 111, 0],
                [131, 131, 0],
                [151, 151, 0],
                [171, 171, 0],
                [191, 191, 0],
                [215, 215, 0],
                [235, 235, 0],
                [255, 255, 0],
            ],
        }
    }

    pub fn all() -> &'static [PlayerColor] {
        &[
            PlayerColor::Red,
            PlayerColor::Blue,
            PlayerColor::Teal,
            PlayerColor::Purple,
            PlayerColor::Orange,
            PlayerColor::Brown,
            PlayerColor::White,
            PlayerColor::Yellow,
        ]
    }
}

impl std::fmt::Display for PlayerColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlayerColor::Red => write!(f, "red"),
            PlayerColor::Blue => write!(f, "blue"),
            PlayerColor::Teal => write!(f, "teal"),
            PlayerColor::Purple => write!(f, "purple"),
            PlayerColor::Orange => write!(f, "orange"),
            PlayerColor::Brown => write!(f, "brown"),
            PlayerColor::White => write!(f, "white"),
            PlayerColor::Yellow => write!(f, "yellow"),
        }
    }
}

impl std::str::FromStr for PlayerColor {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "red" | "r" => Ok(PlayerColor::Red),
            "blue" | "b" => Ok(PlayerColor::Blue),
            "teal" | "t" => Ok(PlayerColor::Teal),
            "purple" | "p" => Ok(PlayerColor::Purple),
            "orange" | "o" => Ok(PlayerColor::Orange),
            "brown" | "n" => Ok(PlayerColor::Brown),
            "white" | "w" => Ok(PlayerColor::White),
            "yellow" | "y" => Ok(PlayerColor::Yellow),
            _ => Err(format!(
                "unknown color: {s}. Expected: red, blue, teal, purple, orange, brown, white, yellow"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_wpe_valid() {
        let mut data = vec![0u8; WPE_SIZE];
        // Set color index 1 to red
        data[4] = 255; // R
        data[5] = 0; // G
        data[6] = 0; // B
        data[7] = 0; // padding

        let palette = Palette::from_wpe(&data).unwrap();
        assert_eq!(palette.colors[1], [255, 0, 0]);
    }

    #[test]
    fn test_from_wpe_invalid_size() {
        let data = vec![0u8; 512];
        assert!(Palette::from_wpe(&data).is_err());
    }

    #[test]
    fn test_rgba_transparent_index_zero() {
        let data = vec![0u8; WPE_SIZE];
        let palette = Palette::from_wpe(&data).unwrap();
        assert_eq!(palette.rgba(0), [0, 0, 0, 0]);
    }

    #[test]
    fn test_rgba_opaque_nonzero_index() {
        let mut data = vec![0u8; WPE_SIZE];
        data[4 * 42] = 100;
        data[4 * 42 + 1] = 150;
        data[4 * 42 + 2] = 200;

        let palette = Palette::from_wpe(&data).unwrap();
        assert_eq!(palette.rgba(42), [100, 150, 200, 255]);
    }

    #[test]
    fn test_from_pcx_valid() {
        // Build a minimal PCX-like file: some header bytes + 0x0C marker + 256*3 palette bytes
        let header = vec![0u8; 128]; // PCX header (not parsed, just filler)
        let mut palette_section = vec![0x0C]; // marker
        let mut rgb_data = vec![0u8; 256 * 3];
        // Set color index 1 to green
        rgb_data[3] = 0;
        rgb_data[4] = 255;
        rgb_data[5] = 0;
        palette_section.extend_from_slice(&rgb_data);

        let mut data = header;
        data.extend_from_slice(&palette_section);

        let palette = Palette::from_pcx(&data).unwrap();
        assert_eq!(palette.colors[1], [0, 255, 0]);
    }

    #[test]
    fn test_from_pcx_too_small() {
        let data = vec![0u8; 100];
        assert!(Palette::from_pcx(&data).is_err());
    }

    #[test]
    fn test_from_pcx_missing_marker() {
        // File big enough but wrong marker byte
        let data = vec![0u8; 900];
        // The marker should be at data.len() - 769, but we left it as 0x00
        let result = Palette::from_pcx(&data);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("missing palette marker"));
    }
}
