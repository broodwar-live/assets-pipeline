use anyhow::{Context, Result, bail};
use bw_assets::casc::CascStorage;
use bw_assets::compose;
use bw_assets::export::{assemble_apng, assemble_avif, export_frames_as_png};
use bw_assets::grp::Grp;
use bw_assets::iscript::{self, Animation};
use bw_assets::manifest::{PALETTE_CANDIDATES, Race, UNITS, UnitEntry, find_unit, units_by_race};
use bw_assets::palette::{Palette, PlayerColor};
use clap::{Parser, Subcommand};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tracing::{debug, error, info, warn};

#[derive(Parser)]
#[command(
    name = "bw-assets",
    about = "Extract and convert StarCraft: Brood War sprites to animated AVIF",
    long_about = "Reads unit sprites from BW's game data (CASC or MPQ), \
                  decodes GRP frames with the unit palette, and exports as PNG sequences \
                  or animated AVIF files."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all known units in the manifest
    List {
        /// Filter by race: terran, protoss, zerg
        #[arg(short, long)]
        race: Option<String>,
    },

    /// Extract a single unit's sprites
    Extract {
        /// Unit name (e.g. "marine", "zergling", "high_templar")
        unit: String,

        /// Path to StarCraft install directory (CASC) or stardat.mpq (MPQ)
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,

        /// Output directory
        #[arg(short, long, default_value = "output")]
        output: PathBuf,

        /// Player color (red, blue, teal, purple, orange, brown, white, yellow)
        #[arg(short, long, default_value = "red")]
        color: String,

        /// Animation to extract (init, idle, walking, attack, death, spell). Omit for all frames.
        #[arg(short, long)]
        animation: Option<String>,

        /// Facing direction 0-16 (0=south, 4=west, 8=north, 12=east). Used with --animation.
        #[arg(short, long, default_value_t = 0)]
        direction: u8,

        /// Frames per second for animation
        #[arg(long, default_value_t = 15)]
        fps: u32,

        /// Only export PNG frames, skip animated image assembly
        #[arg(long)]
        png_only: bool,
    },

    /// Search for files in CASC storage by glob pattern
    Search {
        /// Glob pattern to search for (e.g. "*.wpe", "*.pal", "*palette*")
        pattern: String,

        /// Path to StarCraft install directory (CASC)
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,
    },

    /// Extract all units
    ExtractAll {
        /// Path to StarCraft install directory (CASC) or stardat.mpq (MPQ)
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,

        /// Output directory
        #[arg(short, long, default_value = "output")]
        output: PathBuf,

        /// Player color (red, blue, teal, purple, orange, brown, white, yellow)
        #[arg(short, long, default_value = "red")]
        color: String,

        /// Animation to extract (init, idle, walking, attack, death). Omit for all frames.
        #[arg(short, long)]
        animation: Option<String>,

        /// Facing direction 0-16 (0=south). Used with --animation.
        #[arg(short, long, default_value_t = 0)]
        direction: u8,

        /// Frames per second for animation
        #[arg(long, default_value_t = 15)]
        fps: u32,

        /// Only export PNG frames, skip animated image assembly
        #[arg(long)]
        png_only: bool,
    },

    /// Generate showcase animations (walk right → idle → walk left → idle → attack → loop)
    Showcase {
        /// Path to StarCraft install directory
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,

        /// Output directory
        #[arg(short, long, default_value = "output")]
        output: PathBuf,

        /// Player color
        #[arg(short, long, default_value = "red")]
        color: String,

        /// Uniform canvas size in pixels (all sprites centered on this)
        #[arg(long, default_value_t = 128)]
        canvas_size: u32,

        /// Frames per second
        #[arg(long, default_value_t = 10)]
        fps: u32,
    },

    /// Extract all command card icons (build menu icons for units, buildings, tech)
    Icons {
        /// Path to StarCraft install directory
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,

        /// Output directory
        #[arg(short, long, default_value = "output/icons")]
        output: PathBuf,
    },

    /// Extract unit portrait videos (animated talking heads)
    Portraits {
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,

        #[arg(short, long, default_value = "output/portraits")]
        output: PathBuf,
    },

    /// Extract weapon/attack effect sprites as animated APNGs
    Effects {
        #[arg(long, default_value = "/Applications/StarCraft")]
        game_dir: PathBuf,

        #[arg(short, long, default_value = "output/effects")]
        output: PathBuf,
    },
}

/// Trait abstracting over CASC and MPQ storage backends.
trait Storage {
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>>;
}

impl Storage for CascStorage {
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>> {
        CascStorage::read_file(self, path)
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::List { race } => cmd_list(race),
        Commands::Search { pattern, game_dir } => cmd_search(&pattern, &game_dir),
        Commands::Extract {
            unit,
            game_dir,
            output,
            color,
            animation,
            direction,
            fps,
            png_only,
        } => {
            let player_color = parse_color(&color)?;
            let anim = animation.as_deref().map(parse_animation).transpose()?;
            let mut storage = open_storage(&game_dir)?;
            let anim_data = load_animation_data(&mut *storage)?;
            let entry = find_unit(&unit).with_context(|| {
                format!("unknown unit: {unit}. Run `bw-assets list` to see available units.")
            })?;
            extract_unit(
                entry,
                &mut *storage,
                &output,
                player_color,
                anim,
                direction,
                &anim_data,
                fps,
                png_only,
            )
        }
        Commands::ExtractAll {
            game_dir,
            output,
            color,
            animation,
            direction,
            fps,
            png_only,
        } => {
            let player_color = parse_color(&color)?;
            let anim = animation.as_deref().map(parse_animation).transpose()?;
            let mut storage = open_storage(&game_dir)?;
            let anim_data = load_animation_data(&mut *storage)?;
            cmd_extract_all(
                &mut *storage,
                &output,
                player_color,
                anim,
                direction,
                &anim_data,
                fps,
                png_only,
            )
        }
        Commands::Showcase {
            game_dir,
            output,
            color,
            canvas_size,
            fps,
        } => {
            let player_color = parse_color(&color)?;
            let mut storage = open_storage(&game_dir)?;
            let anim_data = load_animation_data(&mut *storage)?;
            cmd_showcase(&mut *storage, &output, player_color, canvas_size, &anim_data, fps)
        }
        Commands::Icons { game_dir, output } => {
            let mut storage = open_storage(&game_dir)?;
            cmd_icons(&mut *storage, &output)
        }
        Commands::Portraits { game_dir, output } => {
            let mut storage = open_storage(&game_dir)?;
            cmd_portraits(&mut *storage, &output)
        }
        Commands::Effects { game_dir, output } => {
            let mut storage = open_storage(&game_dir)?;
            cmd_effects(&mut *storage, &output)
        }
    }
}

fn open_storage(game_dir: &Path) -> Result<Box<dyn Storage>> {
    // Detect CASC vs MPQ by checking for the Data/ directory
    let data_dir = game_dir.join("Data");
    if data_dir.is_dir() {
        info!(path = %game_dir.display(), "detected CASC storage");
        let storage = CascStorage::open(game_dir)?;
        Ok(Box::new(storage))
    } else if game_dir
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mpq"))
    {
        info!(path = %game_dir.display(), "opening MPQ archive");
        let archive = bw_assets::mpq::MpqArchive::open(game_dir)?;
        Ok(Box::new(MpqStorage(archive)))
    } else {
        bail!(
            "cannot determine storage type for: {}\n\
             Expected a StarCraft install directory (with Data/) or an .mpq file.",
            game_dir.display()
        );
    }
}

/// Wrapper to implement Storage for MpqArchive.
struct MpqStorage(bw_assets::mpq::MpqArchive);

impl Storage for MpqStorage {
    fn read_file(&mut self, path: &str) -> Result<Vec<u8>> {
        self.0.read_file(path)
    }
}

fn cmd_search(pattern: &str, game_dir: &Path) -> Result<()> {
    let storage = CascStorage::open(game_dir)?;
    let results = storage.find_files(pattern)?;

    if results.is_empty() {
        println!("No files matching '{pattern}' found in CASC storage.");
        return Ok(());
    }

    println!("{:<60} SIZE", "FILE");
    println!("{}", "-".repeat(75));
    for (name, size) in &results {
        println!("{:<60} {size:>10}", name);
    }
    println!("\n{} file(s) found", results.len());
    Ok(())
}

fn cmd_list(race_filter: Option<String>) -> Result<()> {
    let units: Vec<&UnitEntry> = match race_filter {
        Some(r) => {
            let race = parse_race(&r)?;
            units_by_race(race)
        }
        None => UNITS.iter().collect(),
    };

    println!("{:<20} {:<10} ARCHIVE", "UNIT", "RACE");
    println!("{}", "-".repeat(60));
    for u in &units {
        println!("{:<20} {:<10} {}", u.name, u.race, u.archive);
    }
    println!("\n{} units total", units.len());
    Ok(())
}

/// Loaded iscript + images.dat data for animation lookups.
struct AnimationData {
    iscript_entries: HashMap<u16, iscript::IscriptEntry>,
    images_dat: Vec<u8>,
    /// GRP filename (lowercased) → image_id, auto-discovered from images.dat + images.tbl
    grp_to_image_id: HashMap<String, u16>,
}

impl AnimationData {
    /// Look up image_id for a GRP path, using the auto-discovered map.
    ///
    /// The images.tbl strings omit the `unit\` prefix that CASC/MPQ paths include
    /// (e.g. tbl has `terran\marine.grp` while CASC uses `unit\terran\marine.grp`).
    /// We try both the full path and the path with `unit\` stripped.
    fn image_id_for_grp(&self, grp_path: &str) -> Option<u16> {
        let normalized = grp_path.to_lowercase().replace('/', "\\");
        self.grp_to_image_id
            .get(&normalized)
            .or_else(|| {
                normalized
                    .strip_prefix("unit\\")
                    .and_then(|stripped| self.grp_to_image_id.get(stripped))
            })
            .copied()
    }
}

fn load_animation_data(storage: &mut dyn Storage) -> Result<AnimationData> {
    let iscript_data = storage
        .read_file(r"scripts\iscript.bin")
        .context("failed to read iscript.bin")?;
    let images_dat = storage
        .read_file(r"arr\images.dat")
        .context("failed to read images.dat")?;
    let images_tbl = storage
        .read_file(r"arr\images.tbl")
        .context("failed to read images.tbl")?;

    let iscript_entries = iscript::parse_iscript(&iscript_data)?;
    let grp_to_image_id = iscript::build_grp_to_image_id_map(&images_dat, &images_tbl)?;
    info!(
        iscript_entries = iscript_entries.len(),
        grp_mappings = grp_to_image_id.len(),
        "loaded animation data"
    );

    Ok(AnimationData {
        iscript_entries,
        images_dat,
        grp_to_image_id,
    })
}

fn cmd_extract_all(
    storage: &mut dyn Storage,
    output: &Path,
    color: PlayerColor,
    anim: Option<Animation>,
    direction: u8,
    anim_data: &AnimationData,
    fps: u32,
    png_only: bool,
) -> Result<()> {
    let mut success = 0;
    let mut failed = 0;

    for entry in UNITS {
        match extract_unit(
            entry, storage, output, color, anim, direction, anim_data, fps, png_only,
        ) {
            Ok(()) => success += 1,
            Err(e) => {
                error!(unit = entry.name, error = %e, "failed to extract");
                failed += 1;
            }
        }
    }

    info!(success, failed, "extraction complete");
    if failed > 0 {
        bail!("{failed} unit(s) failed to extract");
    }
    Ok(())
}

fn extract_unit(
    entry: &UnitEntry,
    storage: &mut dyn Storage,
    output: &Path,
    color: PlayerColor,
    anim: Option<Animation>,
    direction: u8,
    anim_data: &AnimationData,
    fps: u32,
    png_only: bool,
) -> Result<()> {
    info!(unit = entry.name, grp = entry.grp_path, color = %color, "extracting");

    // Load palette and apply player color remapping
    let palette = load_palette(storage)?.with_player_color(color);

    // Load and parse GRP
    let grp_data = storage
        .read_file(entry.grp_path)
        .with_context(|| format!("failed to read GRP: {}", entry.grp_path))?;
    let grp =
        Grp::parse(grp_data).with_context(|| format!("failed to parse GRP: {}", entry.grp_path))?;

    // Determine which frames to extract
    let frame_indices: Option<Vec<usize>> = if let Some(anim_type) = anim {
        resolve_animation_frames(entry, anim_type, direction, anim_data)
    } else {
        None // extract all frames
    };

    let frames = if let Some(ref indices) = frame_indices {
        info!(
            unit = entry.name,
            animation = %anim.unwrap(),
            direction,
            frame_count = indices.len(),
            "extracting animation frames"
        );
        indices
            .iter()
            .filter(|&&i| i < grp.frames.len())
            .map(|&i| grp.decode_frame(i, &palette))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        info!(
            unit = entry.name,
            frames = grp.header.frame_count,
            size = format!("{}x{}", grp.header.width, grp.header.height),
            "extracting all frames"
        );
        grp.decode_all_frames(&palette)?
    };

    // Build output path with animation name if specified
    let anim_suffix = anim.map(|a| a.name()).unwrap_or("all");
    let unit_dir = output.join(entry.race.to_string()).join(entry.name);
    let frames_dir = unit_dir.join(anim_suffix);
    export_frames_as_png(&frames, &frames_dir, entry.name)?;

    if !png_only {
        let anim_path = unit_dir.join(format!("{}_{}.apng", entry.name, anim_suffix));
        assemble_apng(&frames_dir, entry.name, &anim_path, fps)?;
    }

    Ok(())
}

/// Look up image_id for a unit, preferring auto-discovery over hardcoded manifest value.
fn lookup_image_id(entry: &UnitEntry, anim_data: &AnimationData) -> Option<u16> {
    anim_data
        .image_id_for_grp(entry.grp_path)
        .or(Some(entry.image_id))
}

fn resolve_animation_frames(
    entry: &UnitEntry,
    anim_type: Animation,
    direction: u8,
    anim_data: &AnimationData,
) -> Option<Vec<usize>> {
    let image_id = lookup_image_id(entry, anim_data)?;

    // Look up iscript_id for this image
    let iscript_id = match iscript::read_iscript_id_from_images_dat(
        &anim_data.images_dat,
        image_id,
    ) {
        Ok(id) => id,
        Err(e) => {
            warn!(unit = entry.name, image_id, error = %e, "failed to read iscript_id");
            return None;
        }
    };

    debug!(
        unit = entry.name,
        image_id,
        iscript_id,
        "looked up iscript_id"
    );

    // Find the iscript entry
    let iscript_entry = match anim_data.iscript_entries.get(&iscript_id) {
        Some(e) => e,
        None => {
            warn!(unit = entry.name, iscript_id, "iscript entry not found");
            return None;
        }
    };

    // Get framesets for the requested animation
    let framesets = match iscript_entry.animations.get(&anim_type) {
        Some(f) => f,
        None => {
            let available: Vec<_> = iscript_entry.animations.keys().map(|a| a.name()).collect();
            warn!(
                unit = entry.name,
                animation = %anim_type,
                available = ?available,
                "animation not found for this unit"
            );
            return None;
        }
    };

    // Check if this image uses turn graphics (directional frames)
    let turn_graphics =
        iscript::image_uses_turn_graphics(&anim_data.images_dat, image_id).unwrap_or(true);

    let dir = if turn_graphics { direction } else { 0 };
    let indices = iscript::framesets_to_frame_indices(framesets, turn_graphics, dir);

    info!(
        unit = entry.name,
        animation = %anim_type,
        iscript_id,
        framesets = framesets.len(),
        frames = indices.len(),
        "resolved animation frames"
    );

    Some(indices)
}

fn load_palette(storage: &mut dyn Storage) -> Result<Palette> {
    for path in PALETTE_CANDIDATES {
        match storage.read_file(path) {
            Ok(data) => {
                info!(path, size = data.len(), "loaded palette data");
                let palette = if path.ends_with(".pcx") {
                    Palette::from_pcx(&data)
                } else {
                    Palette::from_wpe(&data)
                };
                return palette.map_err(|e| anyhow::anyhow!("invalid palette at {path}: {e}"));
            }
            Err(_) => {
                warn!(path, "palette not found, trying next candidate");
            }
        }
    }
    bail!(
        "could not find unit palette in any of: {:?}",
        PALETTE_CANDIDATES
    );
}

fn cmd_showcase(
    storage: &mut dyn Storage,
    output: &Path,
    color: PlayerColor,
    canvas_size: u32,
    anim_data: &AnimationData,
    fps: u32,
) -> Result<()> {
    let palette = load_palette(storage)?.with_player_color(color);

    // Load tileset backgrounds
    let light_bg = load_tileset_background(storage, canvas_size, "Ice", true);
    // Try multiple tilesets for dark theme, fall back to solid dark
    let dark_bg = load_tileset_background(storage, canvas_size, "Twilight", false)
        .or_else(|| load_tileset_background(storage, canvas_size, "platform", false))
        .or_else(|| load_tileset_background(storage, canvas_size, "ashworld", false))
        .or_else(|| {
            // Solid dark background as fallback
            let mut bg = image::RgbaImage::new(canvas_size, canvas_size);
            for pixel in bg.pixels_mut() {
                *pixel = image::Rgba([18, 18, 24, 255]);
            }
            Some(bg)
        });

    info!(
        light = light_bg.is_some(),
        dark = dark_bg.is_some(),
        "loaded tileset backgrounds"
    );

    // 4 variants: (name, background, animated, format)
    // light/dark: opaque bg → AVIF (small, no alpha needed)
    // transparent: alpha → APNG
    // static: single frame → AVIF
    let variants: &[(&str, Option<&image::RgbaImage>, bool, &str)] = &[
        ("light", light_bg.as_ref(), true, "avif"),
        ("dark", dark_bg.as_ref(), true, "avif"),
        ("transparent", None, true, "apng"),
        ("static", None, false, "avif"),
    ];

    let mut total_success = 0;
    let mut total_failed = 0;

    for &(variant_name, ref bg, animated, format) in variants {
        info!(variant = variant_name, format, "generating variant");
        let variant_dir = output.join(variant_name);
        std::fs::create_dir_all(&variant_dir)?;

        for entry in UNITS {
            match showcase_unit(
                entry, storage, &variant_dir, &palette, canvas_size,
                *bg, anim_data, fps, animated, format,
            ) {
                Ok(()) => total_success += 1,
                Err(e) => {
                    error!(unit = entry.name, variant = variant_name, error = %e, "failed");
                    total_failed += 1;
                }
            }
        }
    }

    info!(
        success = total_success,
        failed = total_failed,
        variants = variants.len(),
        "showcase complete"
    );
    if total_failed > 0 {
        bail!("{total_failed} unit variant(s) failed");
    }
    Ok(())
}

/// Load a tileset and render a background tile from it.
///
/// `bright`: if true, apply a brightness boost (for light theme).
fn load_tileset_background(
    storage: &mut dyn Storage,
    canvas_size: u32,
    tileset_name: &str,
    bright: bool,
) -> Option<image::RgbaImage> {
    let wpe = storage.read_file(&format!(r"TileSet\{tileset_name}.wpe")).ok()?;
    let vr4 = storage.read_file(&format!(r"TileSet\{tileset_name}.vr4")).ok()?;
    let vx4 = storage.read_file(&format!(r"TileSet\{tileset_name}.vx4ex")).ok()?;

    let tileset = bw_assets::tileset::Tileset::load(&wpe, &vr4, &vx4).ok()?;
    info!(tileset = tileset_name, mega_tiles = tileset.num_mega_tiles(), "loaded tileset");

    // Score tiles: uniform ground = high score.
    // Reject tiles with directional patterns (stripes) by checking column/row variance.
    let mut candidates: Vec<(usize, f64)> = Vec::new();
    for id in 0..tileset.num_mega_tiles() {
        if let Some(tile) = tileset.render_mega_tile(id) {
            let w = tile.width() as usize;
            let h = tile.height() as usize;

            // Overall brightness
            let mut sum: f64 = 0.0;
            let mut sum_sq: f64 = 0.0;
            let n = (w * h) as f64;

            // Per-column and per-row average brightness
            let mut col_sums = vec![0.0f64; w];
            let mut row_sums = vec![0.0f64; h];

            for y in 0..h {
                for x in 0..w {
                    let p = tile.get_pixel(x as u32, y as u32);
                    let luma = (p.0[0] as f64 + p.0[1] as f64 + p.0[2] as f64) / 3.0;
                    sum += luma;
                    sum_sq += luma * luma;
                    col_sums[x] += luma;
                    row_sums[y] += luma;
                }
            }

            let avg = sum / n;
            let stddev = ((sum_sq / n) - (avg * avg)).sqrt();

            // Column variance: how much do column averages differ from each other?
            let col_avg: Vec<f64> = col_sums.iter().map(|&s| s / h as f64).collect();
            let col_mean: f64 = col_avg.iter().sum::<f64>() / w as f64;
            let col_var: f64 = col_avg.iter().map(|&c| (c - col_mean).powi(2)).sum::<f64>() / w as f64;

            // Row variance
            let row_avg: Vec<f64> = row_sums.iter().map(|&s| s / w as f64).collect();
            let row_mean: f64 = row_avg.iter().sum::<f64>() / h as f64;
            let row_var: f64 = row_avg.iter().map(|&r| (r - row_mean).powi(2)).sum::<f64>() / h as f64;

            // Directional stripe penalty: high col_var or row_var = stripes
            let stripe_penalty = (col_var.sqrt() + row_var.sqrt()) * 3.0;

            let score = if bright {
                if avg > 80.0 { avg - stddev - stripe_penalty } else { -1.0 }
            } else {
                if avg > 10.0 && avg < 90.0 {
                    (50.0 - (avg - 40.0).abs()) - stddev * 0.5 - stripe_penalty
                } else {
                    -1.0
                }
            };

            if score > 0.0 {
                candidates.push((id, score));
            }
        }
    }

    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    if candidates.is_empty() {
        warn!(tileset = tileset_name, "no suitable ground tiles found");
        return None;
    }

    // Use single best tile repeated — mixing different tiles creates visible striping
    let selection: Vec<usize> = candidates.iter().take(1).map(|&(id, _)| id).collect();
    info!(tileset = tileset_name, tiles = ?selection, "selected background tiles");

    let mut bg = tileset.render_background(canvas_size, canvas_size, &selection);

    if bright {
        // Lighten for light theme
        for pixel in bg.pixels_mut() {
            pixel.0[0] = ((pixel.0[0] as u16 * 3 / 2).min(245)) as u8;
            pixel.0[1] = ((pixel.0[1] as u16 * 3 / 2).min(248)) as u8;
            pixel.0[2] = ((pixel.0[2] as u16 * 3 / 2).min(250)) as u8;
        }
    }

    Some(bg)
}

fn showcase_unit(
    entry: &UnitEntry,
    storage: &mut dyn Storage,
    output: &Path,
    palette: &Palette,
    canvas_size: u32,
    background: Option<&image::RgbaImage>,
    anim_data: &AnimationData,
    fps: u32,
    animated: bool,
    format: &str,
) -> Result<()> {
    let grp_data = storage
        .read_file(entry.grp_path)
        .with_context(|| format!("failed to read GRP: {}", entry.grp_path))?;
    let grp = Grp::parse(grp_data)?;

    // Load turret overlay if this unit has one
    let turret_grp = entry
        .turret_grp
        .and_then(|path| storage.read_file(path).ok())
        .and_then(|data| Grp::parse(data).ok());

    // Look up iscript entry for this unit via auto-discovered image_id
    let image_id = lookup_image_id(entry, anim_data);
    let iscript_entry = image_id
        .and_then(|id| iscript::read_iscript_id_from_images_dat(&anim_data.images_dat, id).ok())
        .and_then(|id| anim_data.iscript_entries.get(&id));

    let turn_graphics = image_id
        .and_then(|id| iscript::image_uses_turn_graphics(&anim_data.images_dat, id).ok())
        .unwrap_or(true);

    let unit_dir = output.join(entry.race.to_string());
    std::fs::create_dir_all(&unit_dir)?;

    if animated {
        let frames = compose::compose_unit_sequence(
            &grp, palette, iscript_entry, turn_graphics,
            canvas_size, background, turret_grp.as_ref(),
        );
        if frames.is_empty() {
            bail!("no frames produced for {}", entry.name);
        }

        let frames_dir = unit_dir.join(format!("{}_frames", entry.name));
        export_frames_as_png(&frames, &frames_dir, entry.name)?;

        match format {
            "avif" => {
                let out = unit_dir.join(format!("{}.avif", entry.name));
                assemble_avif(&frames_dir, entry.name, &out, fps)?;
            }
            _ => {
                let out = unit_dir.join(format!("{}.apng", entry.name));
                assemble_apng(&frames_dir, entry.name, &out, fps)?;
            }
        }
    } else {
        // Static: single SE-facing idle frame (bottom-right perspective)
        const DIR_SE: u8 = 14;
        let idle_frames = iscript_entry
            .and_then(|e| e.animations.get(&Animation::Init))
            .and_then(|fs| fs.iter().next())
            .map(|&base| {
                let dir = if turn_graphics { DIR_SE } else { 0 };
                base as usize + dir as usize
            })
            .unwrap_or(0);

        let mut sprite = grp.decode_frame(idle_frames, palette)
            .with_context(|| format!("failed to decode frame for {}", entry.name))?;

        // Composite turret if available
        if let Some(ref turret) = turret_grp {
            let tidx = idle_frames.min(turret.frames.len().saturating_sub(1));
            if let Ok(turret_frame) = turret.decode_frame(tidx, palette) {
                sprite = compose::overlay_sprites(&sprite, &turret_frame);
            }
        }

        // Composite on background
        let final_img = compose::composite_on_bg(&sprite, canvas_size, background);
        // Save as AVIF (uses image crate's built-in encoder)
        let out_path = unit_dir.join(format!("{}.avif", entry.name));
        final_img.save(&out_path)
            .with_context(|| format!("failed to save {}", out_path.display()))?;
    }

    Ok(())
}

/// Decode the pixel data from a PCX file (RLE-compressed 8-bit image).
///
/// Returns the decoded pixel indices. The PCX 128-byte header is skipped, and
/// decoding stops before the 769-byte palette tail.
fn decode_pcx_pixels(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 128 + 769 {
        bail!("PCX file too small: {} bytes", data.len());
    }

    let x_min = u16::from_le_bytes([data[4], data[5]]);
    let y_min = u16::from_le_bytes([data[6], data[7]]);
    let x_max = u16::from_le_bytes([data[8], data[9]]);
    let y_max = u16::from_le_bytes([data[10], data[11]]);
    let width = (x_max - x_min + 1) as usize;
    let height = (y_max - y_min + 1) as usize;
    let expected = width * height;

    let mut pixels = Vec::with_capacity(expected);
    let mut pos = 128; // skip PCX header
    let palette_start = data.len() - 769; // palette tail starts here

    while pos < palette_start && pixels.len() < expected {
        let byte = data[pos];
        pos += 1;
        if byte >= 0xC0 {
            let count = (byte & 0x3F) as usize;
            if pos < palette_start {
                let value = data[pos];
                pos += 1;
                pixels.extend(std::iter::repeat_n(value, count));
            }
        } else {
            pixels.push(byte);
        }
    }

    pixels.truncate(expected);
    debug!(width, height, decoded = pixels.len(), "decoded PCX pixel data");
    Ok(pixels)
}

/// Build the command card icon palette from ticon.pcx.
///
/// BW's `game\ticon.pcx` is a PCX image used as a color remap table, not a direct
/// palette. The image is 96x1 pixels (6 sets of 16 remap indices). Set 0 is used
/// for normal command icon rendering. Each remap entry maps a GRP pixel index (0-15)
/// to a real palette index in the PCX's embedded 256-color palette.
///
/// This matches the stargus converter's `pcx.mapIndexPalette(16, 0, 0)` call.
fn build_cmdicon_palette(storage: &mut dyn Storage) -> Result<Palette> {
    let ticon_data = storage
        .read_file(r"game\ticon.pcx")
        .context("failed to read ticon.pcx")?;

    // Extract the base 256-color palette from the PCX tail
    let base_palette = Palette::from_pcx(&ticon_data)
        .map_err(|e| anyhow::anyhow!("invalid ticon.pcx palette: {e}"))?;

    // Decode the PCX image pixels — these are the remap table entries
    let remap_pixels = decode_pcx_pixels(&ticon_data)
        .context("failed to decode ticon.pcx pixel data")?;

    if remap_pixels.len() < 16 {
        bail!(
            "ticon.pcx remap table too short: expected at least 16 entries, got {}",
            remap_pixels.len()
        );
    }

    // Apply set 0 (first 16 entries): remap palette indices 0-15
    let mut palette = base_palette.clone();
    for i in 0..16 {
        let remapped_idx = remap_pixels[i] as usize;
        palette.colors[i] = base_palette.colors[remapped_idx];
    }

    debug!(
        sets = remap_pixels.len() / 16,
        "built cmdicon palette from ticon.pcx remap set 0"
    );
    Ok(palette)
}

fn cmd_icons(storage: &mut dyn Storage, output: &Path) -> Result<()> {
    std::fs::create_dir_all(output)?;

    // Load cmdicons.grp — master icon sprite sheet, every build menu icon is a frame
    let grp_data = storage
        .read_file(r"unit\cmdicons\cmdicons.grp")
        .context("failed to read cmdicons.grp")?;
    let grp = Grp::parse(grp_data)?;

    info!(frames = grp.header.frame_count, size = format!("{}x{}", grp.header.width, grp.header.height), "loaded cmdicons.grp");

    // Build the cmdicons palette using ticon.pcx as a remap table.
    //
    // BW's game\ticon.pcx is NOT a direct palette — it's a PCX image whose pixel
    // data is a color index remap table, and whose embedded 256-color palette (the
    // last 769 bytes) is the base palette. The PCX image is 96x1 pixels: 6 sets of
    // 16 remap entries. Set 0 is used for normal command card icon rendering.
    //
    // cmdicons.grp frames use only palette indices 0-15. The remap table maps each
    // GRP index to the actual palette index in the base palette. For example, GRP
    // index 1 -> remap[1] = 135 -> base_palette[135] = RGB(252, 252, 56).
    //
    // This was determined by analyzing ticon.pcx structure (96x1 PCX image with
    // 6 remap sets of 16 values) and confirmed against the Wargus/stargus converter
    // which calls pcx.mapIndexPalette(16, 0, 0) for ticon command icons.
    let palette = build_cmdicon_palette(storage)?;

    // BW icon ID → name mapping. These are the frame indices in cmdicons.grp.
    // Sourced from BWAPI's Icon enum and community documentation.
    let icons: &[(usize, &str, &str)] = &[
        // (frame_index, name, category)
        // ── Terran Units ──
        (0,   "marine",            "terran"),
        (1,   "ghost",             "terran"),
        (2,   "vulture",           "terran"),
        (3,   "goliath",           "terran"),
        (5,   "siege_tank",        "terran"),
        (7,   "scv",               "terran"),
        (8,   "wraith",            "terran"),
        (9,   "science_vessel",    "terran"),
        (11,  "dropship",          "terran"),
        (12,  "battlecruiser",     "terran"),
        (14,  "firebat",           "terran"),
        (15,  "medic",             "terran"),
        (58,  "valkyrie",          "terran"),
        // ── Terran Buildings ──
        (16,  "command_center",    "terran"),
        (17,  "supply_depot",      "terran"),
        (18,  "refinery",          "terran"),
        (19,  "barracks",          "terran"),
        (20,  "academy",           "terran"),
        (21,  "factory",           "terran"),
        (22,  "starport",          "terran"),
        (23,  "science_facility",  "terran"),
        (24,  "engineering_bay",   "terran"),
        (25,  "armory",            "terran"),
        (26,  "missile_turret",    "terran"),
        (27,  "bunker",            "terran"),
        (29,  "comsat_station",    "terran"),
        (30,  "nuclear_silo",      "terran"),
        (35,  "machine_shop",      "terran"),
        // ── Terran Tech ──
        (44,  "stim_pack",         "terran"),
        (47,  "spider_mines",      "terran"),
        (49,  "siege_mode",        "terran"),
        (50,  "defensive_matrix",  "terran"),
        (51,  "irradiate",         "terran"),
        (52,  "yamato_cannon",     "terran"),
        (53,  "cloaking_field",    "terran"),
        (54,  "personnel_cloaking","terran"),
        (55,  "lockdown",          "terran"),
        (56,  "emp_shockwave",     "terran"),
        (57,  "restoration",       "terran"),
        (59,  "optical_flare",     "terran"),
        (60,  "caduceus_reactor",  "terran"),
        (232, "terran_infantry_armor",   "terran"),
        (234, "terran_vehicle_plating",  "terran"),
        (236, "terran_ship_plating",     "terran"),
        (238, "terran_infantry_weapons", "terran"),
        (240, "terran_vehicle_weapons",  "terran"),
        (242, "terran_ship_weapons",     "terran"),
        (248, "u238_shells",       "terran"),
        (250, "ion_thrusters",     "terran"),
        (254, "titan_reactor",     "terran"),
        (256, "ocular_implants",   "terran"),
        (258, "moebius_reactor",   "terran"),
        (260, "apollo_reactor",    "terran"),
        (262, "colossus_reactor",  "terran"),
        (264, "charon_boosters",   "terran"),
        // ── Protoss Units ──
        (64,  "corsair",           "protoss"),
        (66,  "dark_templar",      "protoss"),
        (70,  "probe",             "protoss"),
        (71,  "zealot",            "protoss"),
        (72,  "dragoon",           "protoss"),
        (73,  "high_templar",      "protoss"),
        (75,  "shuttle",           "protoss"),
        (76,  "scout",             "protoss"),
        (77,  "arbiter",           "protoss"),
        (78,  "carrier",           "protoss"),
        (80,  "interceptor",       "protoss"),
        (82,  "reaver",            "protoss"),
        (83,  "observer",          "protoss"),
        (74,  "archon",            "protoss"),
        (67,  "dark_archon",       "protoss"),
        // ── Protoss Buildings ──
        (84,  "nexus",             "protoss"),
        (85,  "robotics_facility", "protoss"),
        (86,  "pylon",             "protoss"),
        (87,  "assimilator",       "protoss"),
        (89,  "observatory",       "protoss"),
        (90,  "gateway",           "protoss"),
        (92,  "photon_cannon",     "protoss"),
        (93,  "citadel_of_adun",   "protoss"),
        (94,  "cybernetics_core",  "protoss"),
        (95,  "templar_archives",  "protoss"),
        (96,  "forge",             "protoss"),
        (97,  "stargate",          "protoss"),
        (99,  "fleet_beacon",      "protoss"),
        (100, "arbiter_tribunal",  "protoss"),
        (101, "robotics_support_bay", "protoss"),
        (102, "shield_battery",    "protoss"),
        // ── Protoss Tech ──
        (103, "psionic_storm",     "protoss"),
        (104, "hallucination",     "protoss"),
        (105, "recall",            "protoss"),
        (106, "stasis_field",      "protoss"),
        (110, "disruption_web",    "protoss"),
        (111, "mind_control",      "protoss"),
        (113, "maelstrom",         "protoss"),
        (114, "feedback",          "protoss"),
        (266, "protoss_ground_weapons", "protoss"),
        (268, "protoss_ground_armor",   "protoss"),
        (270, "protoss_plasma_shields", "protoss"),
        (272, "protoss_air_weapons",    "protoss"),
        (274, "protoss_air_armor",      "protoss"),
        (276, "singularity_charge",     "protoss"),
        (278, "leg_enhancements",       "protoss"),
        (280, "scarab_damage",          "protoss"),
        (282, "reaver_capacity",        "protoss"),
        (284, "gravitic_drive",         "protoss"),
        (286, "sensor_array",           "protoss"),
        (288, "gravitic_boosters",      "protoss"),
        (290, "khaydarin_amulet",       "protoss"),
        (292, "apial_sensors",          "protoss"),
        (294, "gravitic_thrusters",     "protoss"),
        (296, "carrier_capacity",       "protoss"),
        (298, "khaydarin_core",         "protoss"),
        (304, "argus_jewel",            "protoss"),
        (306, "argus_talisman",         "protoss"),
        // ── Zerg Units ──
        (120, "larva",             "zerg"),
        (122, "zergling",          "zerg"),
        (123, "hydralisk",         "zerg"),
        (124, "ultralisk",         "zerg"),
        (126, "drone",             "zerg"),
        (127, "overlord",          "zerg"),
        (128, "mutalisk",          "zerg"),
        (129, "guardian",          "zerg"),
        (130, "queen",             "zerg"),
        (131, "defiler",           "zerg"),
        (132, "scourge",           "zerg"),
        (134, "infested_terran",   "zerg"),
        (61,  "lurker",            "zerg"),
        (62,  "devourer",          "zerg"),
        // ── Zerg Buildings ──
        (135, "hatchery",          "zerg"),
        (136, "lair",              "zerg"),
        (137, "hive",              "zerg"),
        (138, "nydus_canal",       "zerg"),
        (139, "hydralisk_den",     "zerg"),
        (140, "defiler_mound",     "zerg"),
        (141, "greater_spire",     "zerg"),
        (142, "queens_nest",       "zerg"),
        (143, "evolution_chamber", "zerg"),
        (144, "ultralisk_cavern",  "zerg"),
        (145, "spire",             "zerg"),
        (146, "spawning_pool",     "zerg"),
        (147, "creep_colony",      "zerg"),
        (148, "spore_colony",      "zerg"),
        (149, "sunken_colony",     "zerg"),
        (151, "extractor",         "zerg"),
        // ── Zerg Tech ──
        (152, "burrow",            "zerg"),
        (155, "spawn_broodlings",  "zerg"),
        (156, "plague",            "zerg"),
        (157, "dark_swarm",        "zerg"),
        (158, "parasite",          "zerg"),
        (159, "ensnare",           "zerg"),
        (160, "consume",           "zerg"),
        (162, "lurker_aspect",     "zerg"),
        (308, "zerg_melee_attacks",     "zerg"),
        (310, "zerg_missile_attacks",   "zerg"),
        (312, "zerg_carapace",          "zerg"),
        (314, "zerg_flyer_attacks",     "zerg"),
        (316, "zerg_flyer_carapace",    "zerg"),
        (318, "ventral_sacs",           "zerg"),
        (320, "antennae",               "zerg"),
        (322, "pneumatized_carapace",   "zerg"),
        (324, "metabolic_boost",        "zerg"),
        (326, "adrenal_glands",         "zerg"),
        (328, "muscular_augments",      "zerg"),
        (330, "grooved_spines",         "zerg"),
        (332, "gamete_meiosis",         "zerg"),
        (334, "metasynaptic_node",      "zerg"),
        (336, "chitinous_plating",      "zerg"),
        (338, "anabolic_synthesis",     "zerg"),
    ];

    let mut success = 0;
    let mut failed = 0;

    for &(frame_idx, name, category) in icons {
        if frame_idx >= grp.frames.len() {
            warn!(name, frame_idx, "frame index out of range");
            failed += 1;
            continue;
        }

        match grp.decode_frame(frame_idx, &palette) {
            Ok(img) => {
                let dir = output.join(category);
                std::fs::create_dir_all(&dir)?;
                let path = dir.join(format!("{name}.avif"));
                img.save(&path)
                    .with_context(|| format!("failed to save icon: {}", path.display()))?;
                success += 1;
            }
            Err(e) => {
                warn!(name, frame_idx, error = %e, "failed to decode icon");
                failed += 1;
            }
        }
    }

    info!(success, failed, total = icons.len(), "icons extracted");
    Ok(())
}

fn cmd_portraits(storage: &mut dyn Storage, output: &Path) -> Result<()> {
    std::fs::create_dir_all(output)?;

    // (exact CASC path, output name, race category)
    // Paths verified from `bw-assets search "SD\portrait\*\*fid00*"` output
    let portraits: &[(&str, &str, &str)] = &[
        // ── Terran ──
        (r"SD\portrait\tmarine\tmafid00.webm",   "marine",          "terran"),
        (r"SD\portrait\tfirebat\tfbfid00.webm",  "firebat",         "terran"),
        (r"SD\portrait\tghost\tghfid00.webm",    "ghost",           "terran"),
        (r"SD\portrait\tvulture\tvufid00.webm",  "vulture",         "terran"),
        (r"SD\portrait\ttank\ttafid00.webm",     "siege_tank",      "terran"),
        (r"SD\portrait\tgoliath\tgofid00.webm",  "goliath",         "terran"),
        (r"SD\portrait\tphoenix\tphfid00.webm",  "wraith",          "terran"),
        (r"SD\portrait\tdropshi\tdrfid00.webm",  "dropship",        "terran"),
        (r"SD\portrait\tbattlec\tbafid00.webm",  "battlecruiser",   "terran"),
        (r"SD\portrait\tvessel\tvefid00.webm",   "science_vessel",  "terran"),
        (r"SD\portrait\tscv\tscfid00.webm",      "scv",             "terran"),
        (r"SD\portrait\tmedic\TMEfid00.webm",    "medic",           "terran"),
        (r"SD\portrait\tBomber\TBmFid00.webm",   "valkyrie",        "terran"),
        (r"SD\portrait\tSam\Tsmfid00.webm",      "missile_turret",  "terran"),
        (r"SD\portrait\tspider\tmnfid00.webm",   "spider_mine",     "terran"),
        // ── Terran Heroes ──
        (r"SD\portrait\ujim\urafid00.webm",      "jim_raynor",      "terran"),
        (r"SD\portrait\talex\Taxfid00.webm",     "edmund_duke",     "terran"),
        (r"SD\portrait\umengsk\umefid00.webm",   "arcturus_mengsk", "terran"),
        // ── Protoss ──
        (r"SD\portrait\pzealot\pzefid00.webm",   "zealot",          "protoss"),
        (r"SD\portrait\pdragoon\pdrfid00.webm",  "dragoon",         "protoss"),
        (r"SD\portrait\ptemplar\ptefid00.webm",  "high_templar",    "protoss"),
        (r"SD\portrait\udtemplar\udtfid00.webm", "dark_templar",    "protoss"),
        (r"SD\portrait\parchon\parfid00.webm",   "archon",          "protoss"),
        (r"SD\portrait\pDarchon\PDaFid00.webm",  "dark_archon",     "protoss"),
        (r"SD\portrait\ptrilo\ptrfid00.webm",    "reaver",          "protoss"),
        (r"SD\portrait\pwitness\pwifid00.webm",  "observer",        "protoss"),
        (r"SD\portrait\pshuttle\pshfid00.webm",  "shuttle",         "protoss"),
        (r"SD\portrait\pscout\pscfid00.webm",    "scout",           "protoss"),
        (r"SD\portrait\pcarrier\pcafid00.webm",  "carrier",         "protoss"),
        (r"SD\portrait\pinterce\pinfid00.webm",  "interceptor",     "protoss"),
        (r"SD\portrait\parbiter\pabfid00.webm",  "arbiter",         "protoss"),
        (r"SD\portrait\PCORSAIR\PCsFid00.webm",  "corsair",         "protoss"),
        (r"SD\portrait\pprobe\pprfid00.webm",    "probe",           "protoss"),
        // ── Protoss Heroes ──
        (r"SD\portrait\utassadar\utafid00.webm", "tassadar",        "protoss"),
        (r"SD\portrait\uzeratul\uzefid00.webm",  "zeratul",         "protoss"),
        (r"SD\portrait\ufenzeal\ufefid00.webm",  "fenix_zealot",    "protoss"),
        (r"SD\portrait\ufendrag\ufdfid00.webm",  "fenix_dragoon",   "protoss"),
        (r"SD\portrait\pArtanis\PAtFid00.webm",  "artanis",         "protoss"),
        // ── Zerg ──
        (r"SD\portrait\zzergl\zzefid00.webm",    "zergling",        "zerg"),
        (r"SD\portrait\zhydra\zhyfid00.webm",    "hydralisk",       "zerg"),
        (r"SD\portrait\zmutalid\zmufid00.webm",  "mutalisk",        "zerg"),
        (r"SD\portrait\zavenger\zavfid00.webm",  "scourge",         "zerg"),
        (r"SD\portrait\zqueen\zqufid00.webm",    "queen",           "zerg"),
        (r"SD\portrait\zdefiler\zdefid00.webm",  "defiler",         "zerg"),
        (r"SD\portrait\zultra\zulfid00.webm",    "ultralisk",       "zerg"),
        (r"SD\portrait\zguard\zgufid00.webm",    "guardian",         "zerg"),
        (r"SD\portrait\ZDevour\ZDvFid00.webm",   "devourer",        "zerg"),
        (r"SD\portrait\ZLurker\ZLuFid00.webm",   "lurker",          "zerg"),
        (r"SD\portrait\zover\zovfid00.webm",     "overlord",        "zerg"),
        (r"SD\portrait\zdrone\zdrfid00.webm",    "drone",           "zerg"),
        (r"SD\portrait\zlarva\zlafid00.webm",    "larva",           "zerg"),
        (r"SD\portrait\zegg\zegfid00.webm",      "egg",             "zerg"),
        (r"SD\portrait\zinfestt\zbgfid00.webm",  "infested_terran", "zerg"),
        (r"SD\portrait\zbrood\zbrfid00.webm",    "broodling",       "zerg"),
        // ── Zerg Heroes ──
        (r"SD\portrait\uikerr\uikfid00.webm",    "infested_kerrigan","zerg"),
        (r"SD\portrait\ukerr\ukefid00.webm",     "kerrigan",        "zerg"),
    ];

    let mut success = 0;
    let mut failed = 0;

    for &(casc_path, name, category) in portraits {
        let cat_dir = output.join(category);
        std::fs::create_dir_all(&cat_dir)?;

        match storage.read_file(casc_path) {
            Ok(data) => {
                let out_path = cat_dir.join(format!("{name}.webm"));
                std::fs::write(&out_path, &data)?;
                success += 1;
            }
            Err(_) => {
                warn!(name, path = casc_path, "portrait not found");
                failed += 1;
            }
        }
    }

    info!(success, failed, total = portraits.len(), "portraits extracted");
    Ok(())
}

fn cmd_effects(storage: &mut dyn Storage, output: &Path) -> Result<()> {
    std::fs::create_dir_all(output)?;

    let palette = load_palette(storage)?;

    // Effect GRP → (name, category) mapping
    let effects: &[(&str, &str)] = &[
        // ── Explosions ──
        (r"unit\thingy\tbangx.grp",    "explosion_large"),
        (r"unit\thingy\esfsmall.grp",  "explosion_small"),
        (r"unit\thingy\eycblast.grp",  "nuclear_blast"),
        // ── Terran Weapons ──
        (r"unit\thingy\emsbeam.grp",   "yamato_beam"),
        (r"unit\thingy\emp.grp",       "emp_shockwave"),
        (r"unit\thingy\eldlarge.grp",  "lockdown"),
        // ── Protoss Effects ──
        (r"unit\thingy\psistorm.grp",  "psionic_storm"),
        (r"unit\thingy\ebbcloud.grp",  "disruption_web"),
        (r"unit\thingy\PdaParMd.grp",  "dark_archon_maelstrom"),
        (r"unit\thingy\evecast.grp",   "recall"),
        // ── Zerg Effects ──
        (r"unit\thingy\zdvPuke.grp",   "devourer_acid"),
        (r"unit\thingy\sporehit.grp",  "spore_hit"),
        // ── Fire/Smoke ──
        (r"unit\thingy\ofiref.grp",    "fire_large"),
        (r"unit\thingy\ofirec.grp",    "fire_medium"),
        (r"unit\thingy\ofirev.grp",    "fire_small"),
        (r"unit\thingy\gresmoke.grp",  "smoke"),
        // ── Blood/Impact ──
        (r"unit\thingy\bblood03.grp",  "blood_splat"),
        (r"unit\thingy\prubbles.grp",  "protoss_rubble"),
        (r"unit\thingy\zrubbles.grp",  "zerg_rubble"),
        // ── Energy ──
        (r"unit\thingy\elect02.grp",   "electric_spark"),
        (r"unit\thingy\tbmglow.grp",   "terran_muzzle_flash"),
    ];

    let mut success = 0;
    let mut failed = 0;

    for &(grp_path, name) in effects {
        match extract_effect(storage, &palette, grp_path, name, output) {
            Ok(()) => success += 1,
            Err(e) => {
                warn!(name, error = %e, "failed to extract effect");
                failed += 1;
            }
        }
    }

    info!(success, failed, total = effects.len(), "effects extracted");
    Ok(())
}

fn extract_effect(
    storage: &mut dyn Storage,
    palette: &Palette,
    grp_path: &str,
    name: &str,
    output: &Path,
) -> Result<()> {
    let grp_data = storage.read_file(grp_path)
        .with_context(|| format!("failed to read {grp_path}"))?;
    let grp = Grp::parse(grp_data)?;

    // Decode all frames
    let frames: Vec<_> = (0..grp.frames.len())
        .filter_map(|i| grp.decode_frame(i, palette).ok())
        .collect();

    if frames.is_empty() {
        bail!("no frames for {name}");
    }

    // Save as individual PNGs + APNG
    let frames_dir = output.join(format!("{name}_frames"));
    export_frames_as_png(&frames, &frames_dir, name)?;

    let apng_path = output.join(format!("{name}.apng"));
    assemble_apng(&frames_dir, name, &apng_path, 15)?;

    // Also save first frame as static AVIF
    let static_path = output.join(format!("{name}.avif"));
    frames[frames.len() / 2].save(&static_path)
        .with_context(|| format!("failed to save static {name}"))?;

    info!(name, frames = frames.len(), "effect extracted");
    Ok(())
}

fn parse_color(s: &str) -> Result<PlayerColor> {
    s.parse::<PlayerColor>().map_err(|e| anyhow::anyhow!(e))
}

fn parse_animation(s: &str) -> Result<Animation> {
    s.parse::<Animation>().map_err(|e| anyhow::anyhow!(e))
}

fn parse_race(s: &str) -> Result<Race> {
    match s.to_lowercase().as_str() {
        "terran" | "t" => Ok(Race::Terran),
        "protoss" | "p" => Ok(Race::Protoss),
        "zerg" | "z" => Ok(Race::Zerg),
        "neutral" | "n" => Ok(Race::Neutral),
        _ => bail!("unknown race: {s}. Expected: terran, protoss, zerg"),
    }
}
