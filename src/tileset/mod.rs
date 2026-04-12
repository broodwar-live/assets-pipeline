//! BW tileset renderer.
//!
//! Reads CV5 (tile groups), VX4 (mega-tile definitions), VR4 (mini-tile pixels),
//! and WPE (palette) to render actual game terrain tiles.
//!
//! ## Tileset structure
//!
//! - **Mini-tile** (VR4): 8×8 pixels, palette-indexed. The atomic unit.
//! - **Mega-tile** (VX4): 4×4 grid of mini-tiles = 32×32 pixels. What you see in-game.
//! - **Tile group** (CV5): Groups of 16 mega-tile variants for a terrain type.

use crate::palette::Palette;
use anyhow::{bail, Result};
use image::RgbaImage;
use tracing::debug;

/// A loaded tileset ready to render mega-tiles.
pub struct Tileset {
    palette: Palette,
    mini_tiles: Vec<MiniTile>,
    mega_tiles: Vec<MegaTile>,
}

/// 8×8 mini-tile: 64 palette indices.
struct MiniTile {
    pixels: [u8; 64],
}

/// A mega-tile is a 4×4 grid of mini-tile references.
/// Each reference includes the mini-tile index and whether it's horizontally flipped.
struct MegaTile {
    refs: [MiniTileRef; 16], // row-major, 4 columns × 4 rows
}

#[derive(Clone, Copy, Default)]
struct MiniTileRef {
    index: u16,
    flipped: bool,
}

impl Tileset {
    /// Load a tileset from its component files.
    ///
    /// - `wpe_data`: palette (1024 bytes)
    /// - `vr4_data`: mini-tile pixel data
    /// - `vx4_data`: mega-tile definitions (VX4 extended format, 32 bytes each)
    pub fn load(wpe_data: &[u8], vr4_data: &[u8], vx4_data: &[u8]) -> Result<Self> {
        let palette = Palette::from_wpe(wpe_data)?;

        // Parse VR4: each mini-tile is 64 bytes (8×8 palette indices)
        let num_mini = vr4_data.len() / 64;
        let mut mini_tiles = Vec::with_capacity(num_mini);
        for i in 0..num_mini {
            let offset = i * 64;
            let mut pixels = [0u8; 64];
            pixels.copy_from_slice(&vr4_data[offset..offset + 64]);
            mini_tiles.push(MiniTile { pixels });
        }

        // Parse VX4ex: each mega-tile is 32 bytes (16 × u16 mini-tile references)
        // Each u16: bit 0 = horizontal flip, bits 1-15 = mini-tile index
        let entry_size = 32; // VX4 extended
        let num_mega = vx4_data.len() / entry_size;
        let mut mega_tiles = Vec::with_capacity(num_mega);
        for i in 0..num_mega {
            let offset = i * entry_size;
            let mut refs = [MiniTileRef::default(); 16];
            for j in 0..16 {
                let val = u16::from_le_bytes([
                    vx4_data[offset + j * 2],
                    vx4_data[offset + j * 2 + 1],
                ]);
                refs[j] = MiniTileRef {
                    index: val >> 1,
                    flipped: val & 1 != 0,
                };
            }
            mega_tiles.push(MegaTile { refs });
        }

        debug!(
            mini_tiles = mini_tiles.len(),
            mega_tiles = mega_tiles.len(),
            "loaded tileset"
        );

        Ok(Self {
            palette,
            mini_tiles,
            mega_tiles,
        })
    }

    pub fn num_mega_tiles(&self) -> usize {
        self.mega_tiles.len()
    }

    /// Render a single mega-tile (32×32 pixels) to an RGBA image.
    pub fn render_mega_tile(&self, mega_tile_id: usize) -> Option<RgbaImage> {
        let mega = self.mega_tiles.get(mega_tile_id)?;
        let mut img = RgbaImage::new(32, 32);

        for cell in 0..16 {
            let col = (cell % 4) as u32;
            let row = (cell / 4) as u32;
            let mr = &mega.refs[cell];

            if (mr.index as usize) >= self.mini_tiles.len() {
                continue;
            }

            let mini = &self.mini_tiles[mr.index as usize];

            for py in 0..8u32 {
                for px in 0..8u32 {
                    let src_x = if mr.flipped { 7 - px } else { px };
                    let palette_idx = mini.pixels[(py * 8 + src_x) as usize];
                    let rgba = self.palette.rgba(palette_idx);
                    // Tile background: treat index 0 as black, not transparent
                    let pixel = if palette_idx == 0 {
                        [0, 0, 0, 255]
                    } else {
                        [rgba[0], rgba[1], rgba[2], 255]
                    };
                    img.put_pixel(col * 8 + px, row * 8 + py, image::Rgba(pixel));
                }
            }
        }

        Some(img)
    }

    /// Render a tiled background of the given size using the specified mega-tile IDs.
    ///
    /// Tiles are placed in a grid pattern, cycling through the provided tile IDs
    /// for visual variety.
    pub fn render_background(&self, width: u32, height: u32, tile_ids: &[usize]) -> RgbaImage {
        let mut bg = RgbaImage::new(width, height);

        if tile_ids.is_empty() {
            return bg;
        }

        // Pre-render the tile variants
        let rendered: Vec<_> = tile_ids
            .iter()
            .filter_map(|&id| self.render_mega_tile(id))
            .collect();

        if rendered.is_empty() {
            return bg;
        }

        let cols = (width + 31) / 32;
        let rows = (height + 31) / 32;

        for row in 0..rows {
            for col in 0..cols {
                // Pick tile variant based on position for natural-looking variety
                let variant = ((row as usize * 7 + col as usize * 13) ^ (row as usize * 3))
                    % rendered.len();
                let tile = &rendered[variant];

                for ty in 0..32 {
                    for tx in 0..32 {
                        let dx = col * 32 + tx;
                        let dy = row * 32 + ty;
                        if dx < width && dy < height {
                            bg.put_pixel(dx, dy, *tile.get_pixel(tx, ty));
                        }
                    }
                }
            }
        }

        bg
    }
}
