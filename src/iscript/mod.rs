//! Parser for BW's iscript.bin — sprite animation bytecode.
//!
//! Extracts which GRP frame indices each animation type uses per iscript ID,
//! by walking the bytecode and collecting `playfram` values.

use anyhow::{Context, Result, bail};
use std::collections::{BTreeSet, HashMap};
use tracing::debug;

/// Animation types defined in iscript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Animation {
    Init = 0,
    Death = 1,
    GndAttkInit = 2,
    AirAttkInit = 3,
    GndAttkRpt = 5,
    AirAttkRpt = 6,
    CastSpell = 7,
    GndAttkToIdle = 8,
    AirAttkToIdle = 9,
    Walking = 11,
    WalkingToIdle = 12,
    SpecialState1 = 13,
    SpecialState2 = 14,
    AlmostBuilt = 15,
    Built = 16,
    Landing = 17,
    LiftOff = 18,
    IsWorking = 19,
    WorkingToIdle = 20,
    WarpIn = 21,
    Burrow = 25,
    UnBurrow = 26,
}

impl Animation {
    pub fn from_index(i: u8) -> Option<Self> {
        match i {
            0 => Some(Animation::Init),
            1 => Some(Animation::Death),
            2 => Some(Animation::GndAttkInit),
            3 => Some(Animation::AirAttkInit),
            5 => Some(Animation::GndAttkRpt),
            6 => Some(Animation::AirAttkRpt),
            7 => Some(Animation::CastSpell),
            8 => Some(Animation::GndAttkToIdle),
            9 => Some(Animation::AirAttkToIdle),
            11 => Some(Animation::Walking),
            12 => Some(Animation::WalkingToIdle),
            13 => Some(Animation::SpecialState1),
            14 => Some(Animation::SpecialState2),
            15 => Some(Animation::AlmostBuilt),
            16 => Some(Animation::Built),
            17 => Some(Animation::Landing),
            18 => Some(Animation::LiftOff),
            19 => Some(Animation::IsWorking),
            20 => Some(Animation::WorkingToIdle),
            21 => Some(Animation::WarpIn),
            25 => Some(Animation::Burrow),
            26 => Some(Animation::UnBurrow),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Animation::Init => "init",
            Animation::Death => "death",
            Animation::GndAttkInit => "gnd_attack",
            Animation::AirAttkInit => "air_attack",
            Animation::GndAttkRpt => "gnd_attack_repeat",
            Animation::AirAttkRpt => "air_attack_repeat",
            Animation::CastSpell => "cast_spell",
            Animation::GndAttkToIdle => "gnd_attack_to_idle",
            Animation::AirAttkToIdle => "air_attack_to_idle",
            Animation::Walking => "walking",
            Animation::WalkingToIdle => "idle",
            Animation::SpecialState1 => "special1",
            Animation::SpecialState2 => "special2",
            Animation::AlmostBuilt => "almost_built",
            Animation::Built => "built",
            Animation::Landing => "landing",
            Animation::LiftOff => "liftoff",
            Animation::IsWorking => "working",
            Animation::WorkingToIdle => "working_to_idle",
            Animation::WarpIn => "warp_in",
            Animation::Burrow => "burrow",
            Animation::UnBurrow => "unburrow",
        }
    }
}

impl std::fmt::Display for Animation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl std::str::FromStr for Animation {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "init" | "idle" => Ok(Animation::Init),
            "death" => Ok(Animation::Death),
            "gnd_attack" | "attack" => Ok(Animation::GndAttkInit),
            "air_attack" => Ok(Animation::AirAttkInit),
            "walking" | "walk" => Ok(Animation::Walking),
            "walk_to_idle" => Ok(Animation::WalkingToIdle),
            "cast_spell" | "spell" => Ok(Animation::CastSpell),
            "burrow" => Ok(Animation::Burrow),
            "unburrow" => Ok(Animation::UnBurrow),
            _ => Err(format!(
                "unknown animation: {s}. Try: init, idle, walking, attack, death, spell, burrow"
            )),
        }
    }
}

/// Parsed animation data for one iscript entry.
#[derive(Debug)]
pub struct IscriptEntry {
    pub iscript_id: u16,
    /// Map of animation type → set of frameset indices used by that animation.
    pub animations: HashMap<Animation, BTreeSet<u16>>,
}

/// Parse iscript.bin and extract frame usage per animation per iscript ID.
pub fn parse_iscript(data: &[u8]) -> Result<HashMap<u16, IscriptEntry>> {
    if data.len() < 4 {
        bail!("iscript.bin too small");
    }

    // First 2 bytes: offset to entry table
    let entry_table_offset = u16::from_le_bytes([data[0], data[1]]) as usize;

    if entry_table_offset + 4 > data.len() {
        bail!("entry table offset {entry_table_offset} out of bounds");
    }

    // Parse entry table: pairs of (iscript_id, script_offset) terminated by 0xFFFF
    let mut entries = HashMap::new();
    let mut pos = entry_table_offset;

    loop {
        if pos + 4 > data.len() {
            break;
        }

        let iscript_id = u16::from_le_bytes([data[pos], data[pos + 1]]);
        let script_offset = u16::from_le_bytes([data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;

        if iscript_id == 0xFFFF {
            break; // sentinel
        }

        // Parse SCPE header at script_offset
        if let Ok(entry) = parse_scpe_entry(data, iscript_id, script_offset) {
            entries.insert(iscript_id, entry);
        }
    }

    debug!(count = entries.len(), "parsed iscript entries");
    Ok(entries)
}

fn parse_scpe_entry(data: &[u8], iscript_id: u16, offset: usize) -> Result<IscriptEntry> {
    if offset + 8 > data.len() {
        bail!("SCPE header at {offset} out of bounds");
    }

    // Verify SCPE magic
    if &data[offset..offset + 4] != b"SCPE" {
        bail!(
            "expected SCPE magic at {offset}, got {:?}",
            &data[offset..offset + 4]
        );
    }

    // Byte 4 = entry_type, determines number of animation slots
    let entry_type = data[offset + 4];
    let num_slots = num_animation_slots(entry_type);

    let anim_table_start = offset + 8;
    if anim_table_start + num_slots * 2 > data.len() {
        bail!("animation table overflows file");
    }

    let mut animations = HashMap::new();

    for slot in 0..num_slots {
        let anim_offset = u16::from_le_bytes([
            data[anim_table_start + slot * 2],
            data[anim_table_start + slot * 2 + 1],
        ]) as usize;

        if anim_offset == 0 {
            continue; // animation not defined
        }

        if let Some(anim_type) = Animation::from_index(slot as u8) {
            let frames = walk_bytecode_for_frames(data, anim_offset);
            if !frames.is_empty() {
                animations.insert(anim_type, frames);
            }
        }
    }

    Ok(IscriptEntry {
        iscript_id,
        animations,
    })
}

fn num_animation_slots(entry_type: u8) -> usize {
    match entry_type {
        0 | 1 => 2,
        2 => 4,
        12 | 13 => 14,
        14 | 15 => 16,
        20 | 21 => 22,
        23 => 24,
        24 => 26,
        26 | 27 | 28 | 29 => 28,
        // For unknown types, derive from (entry_type + 2) & ~1 (OpenBW approach)
        other => ((other as usize + 2) & !1).min(28),
    }
}

/// Walk bytecode starting at `offset`, collecting all `playfram` frame values.
/// Returns the set of frameset indices encountered.
fn walk_bytecode_for_frames(data: &[u8], start: usize) -> BTreeSet<u16> {
    let mut frames = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut stack = vec![start];

    while let Some(pos) = stack.pop() {
        if !visited.insert(pos) || pos >= data.len() {
            continue;
        }

        let mut pc = pos;
        loop {
            if pc >= data.len() || visited.contains(&pc) && pc != pos {
                break;
            }
            if pc != pos {
                visited.insert(pc);
            }

            let opcode = data[pc];
            pc += 1;

            match opcode {
                0x00 => {
                    // playfram u16
                    if pc + 2 > data.len() {
                        break;
                    }
                    let frame = u16::from_le_bytes([data[pc], data[pc + 1]]);
                    frames.insert(frame);
                    pc += 2;
                }
                0x01 => {
                    pc += 2;
                } // playframtile u16
                0x02 => {
                    pc += 1;
                } // sethorpos i8
                0x03 => {
                    pc += 1;
                } // setvertpos i8
                0x04 => {
                    pc += 2;
                } // setpos i8 i8
                0x05 => {
                    pc += 1;
                } // wait u8
                0x06 => {
                    pc += 2;
                } // waitrand u8 u8
                0x07 => {
                    // goto u16
                    if pc + 2 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc], data[pc + 1]]) as usize;
                    stack.push(target);
                    break; // unconditional jump ends this linear run
                }
                0x08 | 0x09 => {
                    pc += 4;
                } // imgol/imgul: u16 i8 i8
                0x0A | 0x0B => {
                    pc += 2;
                } // imgolorig/switchul: u16
                0x0C => {} // unknown, no params
                0x0D | 0x0E => {
                    pc += 4;
                } // imgoluselo/imguluselo: u16 i8 i8
                0x0F | 0x10 | 0x11 => {
                    pc += 4;
                } // sprol/highsprol/lowsprul: u16 u8 u8
                0x12 => {
                    pc += 2;
                } // uflunstable: u16
                0x13 | 0x14 => {
                    pc += 4;
                } // spruluselo/sprul: u16 u8 u8
                0x15 => {
                    pc += 3;
                } // sproluselo: u16 u8
                0x16 => {
                    break;
                } // end
                0x17 => {
                    pc += 1;
                } // setflipstate u8
                0x18 => {
                    pc += 2;
                } // playsnd u16
                0x19 | 0x1C => {
                    // playsndrand/attackmelee: u8 count, then count * u16
                    if pc >= data.len() {
                        break;
                    }
                    let count = data[pc] as usize;
                    pc += 1 + count * 2;
                }
                0x1A => {
                    pc += 4;
                } // playsndbtwn: u16 u16
                0x1B => {} // domissiledmg
                0x1D => {} // followmaingraphic
                0x1E => {
                    // randcondjmp: u8 chance, u16 offset
                    if pc + 3 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc + 1], data[pc + 2]]) as usize;
                    stack.push(target); // follow branch
                    pc += 3; // also continue linear
                }
                0x1F | 0x20 => {
                    pc += 1;
                } // turnccwise/turncwise: u8
                0x21 => {} // turn1cwise
                0x22 => {
                    pc += 1;
                } // turnrand: u8
                0x23 => {
                    pc += 1;
                } // setspawnframe: u8
                0x24 => {
                    pc += 1;
                } // sigorder: u8
                0x25 => {
                    pc += 1;
                } // attackwith: u8
                0x26 | 0x27 => {} // attack/castspell
                0x28 => {
                    pc += 1;
                } // useweapon: u8
                0x29 => {
                    pc += 1;
                } // move: u8
                0x2A => {} // gotorepeatattk
                0x2B | 0x2C => {
                    pc += 1;
                } // engframe/engset: u8
                0x2D => {} // hidden cursor marker
                0x2E | 0x2F => {} // nobrkcodestart/end
                0x30 => {
                    break;
                } // ignorerest — stops until next anim call
                0x31 => {
                    pc += 1;
                } // attkshiftproj: u8
                0x32 | 0x33 => {} // tmprmgraphicstart/end
                0x34 => {
                    pc += 1;
                } // setfldirect: u8
                0x35 => {
                    // call: u16 offset
                    if pc + 2 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc], data[pc + 1]]) as usize;
                    stack.push(target); // follow subroutine
                    pc += 2;
                }
                0x36 => {
                    break;
                } // return
                0x37 => {
                    pc += 2;
                } // setflspeed: u16
                0x38 => {
                    pc += 1;
                } // creategasoverlays: u8
                0x39 => {
                    // pwrupcondjmp: u16
                    if pc + 2 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc], data[pc + 1]]) as usize;
                    stack.push(target);
                    pc += 2;
                }
                0x3A => {
                    // trgtrangecondjmp: u16 range, u16 offset
                    if pc + 4 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc + 2], data[pc + 3]]) as usize;
                    stack.push(target);
                    pc += 4;
                }
                0x3B | 0x3C => {
                    // trgtarccondjmp/curdirectcondjmp: u16 u16 u16
                    if pc + 6 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc + 4], data[pc + 5]]) as usize;
                    stack.push(target);
                    pc += 6;
                }
                0x3D => {
                    pc += 2;
                } // imgulnextid: i8 i8
                0x3E => {} // unknown
                0x3F => {
                    // liftoffcondjmp: u16
                    if pc + 2 > data.len() {
                        break;
                    }
                    let target = u16::from_le_bytes([data[pc], data[pc + 1]]) as usize;
                    stack.push(target);
                    pc += 2;
                }
                0x40 => {
                    pc += 2;
                } // warpoverlay: u16
                0x41 => {
                    pc += 1;
                } // orderdone: u8
                0x42 => {
                    pc += 4;
                } // grdsprol: u16 u8 u8
                0x43 => {} // unknown
                0x44 => {} // dogrddamage
                _ => {
                    // Unknown opcode — stop walking this path
                    break;
                }
            }
        }
    }

    frames
}

/// Number of image entries in images.dat.
const NUM_IMAGES: usize = 999;

/// Column-major layout offsets for images.dat (37962 bytes total).
///
/// BW .dat files use column-major format: all values of field 1 first, then
/// all values of field 2, etc. This is NOT row-major (i.e., not 38-byte records).
///
/// Layout (14 fields, 999 entries each):
///   Offset   Span     Field                Type
///   0        3996     grp_file             999 × u32 (index into images.tbl)
///   3996     999      gfx_turns            999 × u8  (1 = directional frames)
///   4995     999      clickable            999 × u8
///   5994     999      use_full_iscript     999 × u8
///   6993     999      draw_if_cloaked      999 × u8
///   7992     999      draw_function        999 × u8
///   8991     999      remapping            999 × u8
///   9990     3996     iscript_id           999 × u32
///   13986    3996     shield_overlay       999 × u32
///   17982    3996     attack_overlay       999 × u32
///   21978    3996     damage_overlay       999 × u32
///   25974    3996     special_overlay      999 × u32
///   29970    3996     landing_dust_overlay 999 × u32
///   33966    3996     lift_off_dust_overlay 999 × u32
///                                          Total: 37962 bytes
const COL_GRP_FILE: usize = 0;
const COL_GFX_TURNS: usize = NUM_IMAGES * 4; // 3996
const COL_ISCRIPT_ID: usize = COL_GFX_TURNS + NUM_IMAGES * 6; // 3996 + 6*999 = 9990

/// Read images.dat to get iscript_id for a given image index.
///
/// images.dat uses column-major layout — see [`COL_ISCRIPT_ID`].
pub fn read_iscript_id_from_images_dat(data: &[u8], image_id: u16) -> Result<u16> {
    let idx = image_id as usize;
    if idx >= NUM_IMAGES {
        bail!("image_id {image_id} out of range (max {})", NUM_IMAGES - 1);
    }

    let offset = COL_ISCRIPT_ID + idx * 4;
    if offset + 4 > data.len() {
        bail!(
            "image_id {image_id} out of range for images.dat (size {})",
            data.len()
        );
    }

    let id = u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ]);
    Ok(id as u16)
}

/// Check if an image uses turn graphics (directional frames in sets of 17).
///
/// images.dat uses column-major layout — see [`COL_GFX_TURNS`].
pub fn image_uses_turn_graphics(data: &[u8], image_id: u16) -> Result<bool> {
    let idx = image_id as usize;
    if idx >= NUM_IMAGES {
        bail!("image_id {image_id} out of range (max {})", NUM_IMAGES - 1);
    }

    let offset = COL_GFX_TURNS + idx;
    if offset >= data.len() {
        bail!("image_id {image_id} out of range for gfx_turns");
    }

    Ok(data[offset] != 0)
}

/// Given a set of frameset base indices from playfram opcodes and whether the
/// image uses turn graphics, compute the actual GRP frame indices to extract.
///
/// If turn_graphics is true, each frameset base represents 17 frames (one per direction).
/// We return frames for direction 0 (south-facing, the "default" view).
pub fn framesets_to_frame_indices(
    framesets: &BTreeSet<u16>,
    turn_graphics: bool,
    direction: u8,
) -> Vec<usize> {
    if turn_graphics {
        framesets
            .iter()
            .map(|&base| base as usize + direction as usize)
            .collect()
    } else {
        framesets.iter().map(|&f| f as usize).collect()
    }
}

/// Parse BW's .tbl string table format.
///
/// Format: u16 count, then count × u16 offsets, then null-terminated strings.
/// Returns a Vec of strings indexed by their position.
fn parse_tbl(data: &[u8]) -> Result<Vec<String>> {
    if data.len() < 2 {
        bail!("tbl file too small");
    }
    let count = u16::from_le_bytes([data[0], data[1]]) as usize;
    let mut strings = Vec::with_capacity(count);

    for i in 0..count {
        let off_pos = 2 + i * 2;
        if off_pos + 2 > data.len() {
            break;
        }
        let str_offset = u16::from_le_bytes([data[off_pos], data[off_pos + 1]]) as usize;
        if str_offset >= data.len() {
            strings.push(String::new());
            continue;
        }
        // Read null-terminated string
        let end = data[str_offset..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| str_offset + p)
            .unwrap_or(data.len());
        let s = String::from_utf8_lossy(&data[str_offset..end]).into_owned();
        strings.push(s);
    }

    Ok(strings)
}

/// Build a mapping from GRP filename (lowercased, backslash-normalized) to image_id.
///
/// Reads images.dat (column-major, grp_file column at offset 0) and images.tbl
/// (string table) to automatically discover which image_id corresponds to each
/// GRP filename.
///
/// Multiple images can share the same GRP (main sprite, shadow, overlay, etc.).
/// We keep the *first* (lowest) image_id for each GRP, which is the main sprite
/// and has the correct iscript entry with all animations.
pub fn build_grp_to_image_id_map(
    images_dat: &[u8],
    images_tbl: &[u8],
) -> Result<HashMap<String, u16>> {
    let strings = parse_tbl(images_tbl)?;
    let num_images = images_dat.len() / 38; // 37962 / 38 = 999
    let mut map = HashMap::new();

    for image_id in 0..num_images {
        // Column-major: grp_file column starts at offset 0, each entry is u32
        let grp_offset_pos = COL_GRP_FILE + image_id * 4;
        if grp_offset_pos + 4 > images_dat.len() {
            break;
        }
        let tbl_index = u32::from_le_bytes([
            images_dat[grp_offset_pos],
            images_dat[grp_offset_pos + 1],
            images_dat[grp_offset_pos + 2],
            images_dat[grp_offset_pos + 3],
        ]) as usize;

        if tbl_index > 0 && tbl_index <= strings.len() {
            // tbl indices are 1-based
            let grp_name = &strings[tbl_index - 1];
            if !grp_name.is_empty() {
                let normalized = grp_name.to_lowercase().replace('/', "\\");
                // Keep first (lowest) image_id — that's the main sprite
                map.entry(normalized).or_insert(image_id as u16);
            }
        }
    }

    debug!(entries = map.len(), "built GRP → image_id map");
    Ok(map)
}
