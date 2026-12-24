🇰🇷 [한국어](README.ko.md)

<p align="center">
  <a href="https://github.com/broodwar-live/assets-pipeline#readme">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset=".github/assets/banner-dark.png">
      <img alt="bw-assets: game sprites in, animated PNGs out" src=".github/assets/banner-light.png" width="100%">
    </picture>
  </a>
</p>

Asset extraction pipeline for [broodwar.live](https://github.com/broodwar-live) — extracts original StarCraft: Brood War unit sprites from game data and converts them to animated APNG for use on the web.

**Pipeline:** `CASC/MPQ → GRP sprites + palette → PNG frames → animated APNG`

## Legal Disclaimer

This tool extracts assets from StarCraft: Brood War, which is the property of Blizzard Entertainment, Inc. / Microsoft Corporation. "StarCraft" and "Brood War" are registered trademarks of Blizzard Entertainment. This is a free, open-source, non-commercial tool created for a community fan project. You must own a copy of StarCraft: Brood War to use this tool.

## Prerequisites

- **Rust** (edition 2024, stable toolchain)
- **ffmpeg** (for animated APNG output)
- **StarCraft: Brood War** — either SC:Remastered (CASC) or classic install (MPQ)
- **CMake** build tools (for compiling vendored CascLib)

## Build

```bash
cargo build --release
```

## Usage

### List available units

```bash
bw-assets list
bw-assets list --race zerg
bw-assets list -r t   # shorthand: t, p, z
```

### Extract a single unit

```bash
# SC:Remastered (auto-detects CASC storage)
bw-assets extract marine --game-dir /Applications/StarCraft

# Classic MPQ install
bw-assets extract marine --game-dir /path/to/stardat.mpq
```

Output:
```
output/terran/marine/
  frames/
    marine_0000.png ... marine_0228.png
  marine.apng
```

### Extract all 42 units

```bash
bw-assets extract-all --game-dir /Applications/StarCraft
```

### PNG only (skip animation assembly)

```bash
bw-assets extract marine --png-only
```

### Search CASC storage

```bash
bw-assets search "*.grp" --game-dir /Applications/StarCraft
bw-assets search "unit\\terran\\*"
```

### Verbose logging

```bash
RUST_LOG=debug bw-assets extract marine
```

## Architecture

```
src/
├── main.rs          CLI (clap) — list, extract, extract-all, search
├── lib.rs           Public API
├── casc/
│   ├── mod.rs       CASC storage reader (FFI to CascLib)
│   └── ffi.rs       Minimal CascLib C FFI bindings
├── mpq/mod.rs       MPQ archive reader (wraps `mpq` crate)
├── grp/mod.rs       GRP sprite decoder (custom RLE implementation)
├── palette/mod.rs   WPE + PCX palette loader
├── manifest.rs      Unit name → GRP path mapping (42 units)
└── export/mod.rs    PNG frame export + ffmpeg APNG assembly

vendor/
└── CascLib/         Vendored CascLib (git submodule, MIT license)
```

### Storage Backends

The tool auto-detects the storage format:

- **CASC** (SC:Remastered) — uses vendored [CascLib](https://github.com/ladislav-zezula/CascLib) via FFI. The tool detects CASC by checking for a `Data/` directory.
- **MPQ** (classic 1.16.1) — uses the [`mpq`](https://crates.io/crates/mpq) crate. Triggered when `--game-dir` points to an `.mpq` file.

### File Formats

#### GRP (Graphic Resource)

BW's sprite format. Each GRP contains all animation frames for a unit.

| Section | Size | Description |
|---------|------|-------------|
| Header | 6 bytes | Frame count (u16), canvas width (u16), canvas height (u16) |
| Frame headers | 8 bytes each | x/y offset (u8), width/height (u8), data offset (u32) |
| Frame data | variable | Line offset table (u16 per row) + RLE scanlines |

**RLE encoding** (per scanline):
- `0x80-0xFF`: Transparency run — `(byte & 0x7F)` transparent pixels
- `0x40-0x7F`: Repeat run — next byte repeated `(byte & 0x3F)` times
- `0x00-0x3F`: Literal run — next `(byte & 0x3F)` bytes are raw palette indices

#### Palettes

- **WPE**: 256-color palette, 1024 bytes (256 × RGBX). Used in classic MPQ.
- **PCX**: Unit palette embedded as a PCX trailer — last 769 bytes: `0x0C` marker + 256 × RGB. Used in SC:R CASC (`game\tunit.pcx`).

### Unit GRP Naming

BW uses internal codenames for many units, not their in-game names:

| Unit | GRP filename | Codename |
|------|-------------|----------|
| Wraith | `phoenix.grp` | Phoenix |
| Battlecruiser | `battlecr.grp` | — |
| Science Vessel | `wessel.grp` | — |
| Valkyrie | `bomber.grp` | Bomber |
| High Templar | `templar.grp` | — |
| Dark Templar | `dtemplar.grp` | — |
| Reaver | `trilob.grp` | Trilobyte |
| Observer | `witness.grp` | Witness |
| Scourge | `avenger.grp` | Avenger |
| Lurker | `lurker.grp` | — |

### Player Colors

Palette indices 8-15 are **player color slots**. In-game, BW remaps these to the player's team color (red, blue, teal, etc.). In extracted sprites they appear as magenta/pink — this is expected. Player color remapping is listed as future work.

## Future Work

- [ ] Player color remapping (apply team colors to indices 8-15)
- [ ] Frame range selection (extract only idle, walk, or attack animations)
- [ ] Animation metadata from `iscript.bin`
- [ ] Building sprites (structures)
- [ ] Sprite sheet output (single image grid)
- [ ] AVIF output (requires `libaom-av1` in ffmpeg)
