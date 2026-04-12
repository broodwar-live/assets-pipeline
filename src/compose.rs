//! Compose multi-phase animation sequences from GRP frames.
//!
//! Builds a walk-right → turn → walk-left → turn → attack → idle sequence
//! with smooth directional rotation transitions and natural pacing.

use crate::grp::Grp;
use crate::iscript::{self, Animation, IscriptEntry};
use crate::palette::Palette;
use image::RgbaImage;
use tracing::{debug, warn};

/// BW uses 17 directions per frameset (0-16).
///
///  0  = South (down, toward camera)
///  4  = West (left)
///  8  = North (up, away from camera)
///  12 = East (right)
const DIR_SOUTH: u8 = 0;
const DIR_EAST: u8 = 12;
const DIR_WEST: u8 = 4;

/// Compose a full showcase animation for a unit.
///
/// The sequence starts and ends at idle-south so the APNG loop is seamless:
///
///   1. Idle south (starting pose)
///   2. Turn south → east
///   3. Walk east (×2 cycles)
///   4. Idle east (~1s)
///   5. Turn east → west (through south)
///   6. Walk west (×2 cycles)
///   7. Idle west (~1s)
///   8. Turn west → east (through south)
///   9. Idle east (wind-up) → Attack east
///  10. Idle east (settle)
///  11. Turn east → south (return to start)
///
/// The first and last frames are both idle-south, making the loop invisible.
pub fn compose_unit_sequence(
    grp: &Grp,
    palette: &Palette,
    iscript_entry: Option<&IscriptEntry>,
    turn_graphics: bool,
    canvas_size: u32,
    background: Option<&RgbaImage>,
    turret_grp: Option<&Grp>,
) -> Vec<RgbaImage> {
    let mut seq = Vec::new();

    let idle_s = resolve(iscript_entry, Animation::Init, DIR_SOUTH, turn_graphics);
    let idle_r = resolve(iscript_entry, Animation::Init, DIR_EAST, turn_graphics);
    let idle_l = resolve(iscript_entry, Animation::Init, DIR_WEST, turn_graphics);
    let walk_r = resolve(iscript_entry, Animation::Walking, DIR_EAST, turn_graphics);
    let walk_l = resolve(iscript_entry, Animation::Walking, DIR_WEST, turn_graphics);
    let attack = resolve(iscript_entry, Animation::GndAttkInit, DIR_EAST, turn_graphics)
        .or_else(|| resolve(iscript_entry, Animation::AirAttkInit, DIR_EAST, turn_graphics));

    // Base frameset for turn transitions (first frameset of Init)
    let idle_frameset = iscript_entry
        .and_then(|e| e.animations.get(&Animation::Init))
        .and_then(|fs| fs.iter().next().copied());

    // Fallback for units with no animation data
    if walk_r.is_none() && idle_r.is_none() && idle_s.is_none() && attack.is_none() {
        debug!("no animation data, using first frames as fallback");
        for i in 0..grp.frames.len().min(8) {
            if let Ok(frame) = grp.decode_frame(i, palette) {
                seq.push(composite_on_canvas(&frame, canvas_size, background));
            }
        }
        return seq;
    }

    let ctx = FrameCtx { grp, palette, canvas_size, background, turret_grp };

    // ── 1. Idle south (starting pose, ~0.8s) ──
    append_looped(&ctx, &idle_s, 8, &mut seq);

    // ── 2. Turn south → east ──
    if turn_graphics {
        append_turn(&ctx, idle_frameset, &direction_path(DIR_SOUTH, DIR_EAST), &mut seq);
    }

    // ── 3. Walk east ──
    append_looped(&ctx, &walk_r, 10, &mut seq);

    // ── 4. Idle east (~1s) ──
    append_looped(&ctx, &idle_r, 10, &mut seq);

    // ── 5. Turn east → west (through south) ──
    if turn_graphics {
        append_turn(&ctx, idle_frameset, &direction_path(DIR_EAST, DIR_WEST), &mut seq);
    }

    // ── 6. Walk west ──
    append_looped(&ctx, &walk_l, 10, &mut seq);

    // ── 7. Idle west (~1s) ──
    append_looped(&ctx, &idle_l, 10, &mut seq);

    // ── 8. Turn west → east (through south) ──
    if turn_graphics {
        append_turn(&ctx, idle_frameset, &direction_path(DIR_WEST, DIR_EAST), &mut seq);
    }

    // ── 9. Attack east ──
    if attack.is_some() {
        append_looped(&ctx, &idle_r, 6, &mut seq);
        append_looped(&ctx, &attack, 0, &mut seq);
    }

    // ── 10. Idle east (settle, ~0.6s) ──
    append_looped(&ctx, &idle_r, 6, &mut seq);

    // ── 11. Turn east → south (return to starting pose) ──
    if turn_graphics {
        append_turn(&ctx, idle_frameset, &direction_path(DIR_EAST, DIR_SOUTH), &mut seq);
    }

    seq
}

struct FrameCtx<'a> {
    grp: &'a Grp,
    palette: &'a Palette,
    canvas_size: u32,
    background: Option<&'a RgbaImage>,
    turret_grp: Option<&'a Grp>,
}

impl FrameCtx<'_> {
    fn decode(&self, frame_idx: usize) -> Option<RgbaImage> {
        if frame_idx >= self.grp.frames.len() {
            return None;
        }
        let body = self.grp.decode_frame(frame_idx, self.palette).ok()?;

        // Composite turret on top of body if available
        let sprite = if let Some(turret) = self.turret_grp {
            let turret_idx = frame_idx.min(turret.frames.len().saturating_sub(1));
            if let Ok(turret_frame) = turret.decode_frame(turret_idx, self.palette) {
                overlay_centered(&body, &turret_frame)
            } else {
                body
            }
        } else {
            body
        };

        Some(composite_on_canvas(&sprite, self.canvas_size, self.background))
    }
}

/// Overlay `top` centered on `bottom`, alpha-compositing.
fn overlay_centered(bottom: &RgbaImage, top: &RgbaImage) -> RgbaImage {
    let mut result = bottom.clone();
    let bw = bottom.width();
    let bh = bottom.height();
    let tw = top.width();
    let th = top.height();

    let ox = (bw as i32 - tw as i32) / 2;
    let oy = (bh as i32 - th as i32) / 2;

    for y in 0..th {
        for x in 0..tw {
            let dx = ox + x as i32;
            let dy = oy + y as i32;
            if dx >= 0 && dx < bw as i32 && dy >= 0 && dy < bh as i32 {
                let pixel = top.get_pixel(x, y);
                if pixel.0[3] == 255 {
                    result.put_pixel(dx as u32, dy as u32, *pixel);
                } else if pixel.0[3] > 0 {
                    let bg = result.get_pixel(dx as u32, dy as u32);
                    let a = pixel.0[3] as f32 / 255.0;
                    let r = (pixel.0[0] as f32 * a + bg.0[0] as f32 * (1.0 - a)) as u8;
                    let g = (pixel.0[1] as f32 * a + bg.0[1] as f32 * (1.0 - a)) as u8;
                    let b = (pixel.0[2] as f32 * a + bg.0[2] as f32 * (1.0 - a)) as u8;
                    result.put_pixel(dx as u32, dy as u32, image::Rgba([r, g, b, 255]));
                }
            }
        }
    }

    result
}

/// Append frames, looping enough times to hit ~`target` frames.
/// If target is 0, play the animation exactly once.
fn append_looped(
    ctx: &FrameCtx,
    indices: &Option<Vec<usize>>,
    target: usize,
    seq: &mut Vec<RgbaImage>,
) {
    let indices = match indices {
        Some(v) if !v.is_empty() => v,
        _ => return,
    };

    let loops = if target == 0 {
        1
    } else {
        (target / indices.len()).max(1)
    };

    for _ in 0..loops {
        for &idx in indices {
            if let Some(frame) = ctx.decode(idx) {
                seq.push(frame);
            }
        }
    }
}

/// Append one idle frame per intermediate direction for a smooth turn.
///
/// Uses the first frameset from the Init animation at each direction.
/// Each intermediate direction gets 2 frames for a smooth rotation
/// (at 10fps that's ~200ms per step).
fn append_turn(
    ctx: &FrameCtx,
    idle_frameset_base: Option<u16>,
    directions: &[u8],
    seq: &mut Vec<RgbaImage>,
) {
    let base = match idle_frameset_base {
        Some(b) => b as usize,
        None => return,
    };

    // Skip first and last (those are the directions we're already
    // showing in the idle/walk phases)
    let intermediates = if directions.len() > 2 {
        &directions[1..directions.len() - 1]
    } else {
        return; // no intermediate steps needed
    };

    for &dir in intermediates {
        let frame_idx = base + dir as usize;
        // Show each intermediate direction for 2 frames
        if let Some(frame) = ctx.decode(frame_idx) {
            seq.push(frame.clone());
            seq.push(frame);
        }
    }
}

/// Compute the shortest clockwise path of directions between `from` and `to`.
///
/// BW directions wrap at 17 (0-16 are unique, 17 ≡ 0).
/// We always go through south (direction 0) as it's the most natural
/// visual path — the unit turns "toward the camera."
fn direction_path(from: u8, to: u8) -> Vec<u8> {
    let mut path = Vec::new();

    // Going clockwise: from → from+1 → ... → to (mod 17)
    // Going counter-clockwise: from → from-1 → ... → to (mod 17)
    // Pick the one that passes through south (0) for a natural look.

    // Clockwise distance (increasing direction numbers, wrapping at 17)
    let cw_dist = if to >= from {
        to - from
    } else {
        17 - from + to
    };

    // Counter-clockwise distance
    let ccw_dist = if from >= to {
        from - to
    } else {
        17 - to + from
    };

    // Check which path goes through south (dir 0)
    // Clockwise from `from`: does it pass through 0 before reaching `to`?
    let cw_through_south = from > to || to == 0;
    let ccw_through_south = to > from || from == 0;

    // Prefer the path through south, breaking ties by shorter distance
    let go_clockwise = if cw_through_south && !ccw_through_south {
        true
    } else if ccw_through_south && !cw_through_south {
        false
    } else {
        cw_dist <= ccw_dist
    };

    if go_clockwise {
        let mut d = from;
        for _ in 0..=cw_dist {
            path.push(d);
            d = (d + 1) % 17;
        }
    } else {
        let mut d = from;
        for _ in 0..=ccw_dist {
            path.push(d);
            d = if d == 0 { 16 } else { d - 1 };
        }
    }

    path
}

fn resolve(
    entry: Option<&IscriptEntry>,
    anim: Animation,
    direction: u8,
    turn_graphics: bool,
) -> Option<Vec<usize>> {
    let entry = entry?;
    let framesets = entry.animations.get(&anim)?;
    if framesets.is_empty() {
        return None;
    }
    let dir = if turn_graphics { direction } else { 0 };
    Some(iscript::framesets_to_frame_indices(framesets, turn_graphics, dir))
}

/// Composite a sprite centered on a canvas, optionally over a background image.
fn composite_on_canvas(sprite: &RgbaImage, canvas_size: u32, background: Option<&RgbaImage>) -> RgbaImage {
    let mut canvas = match background {
        Some(bg) => bg.clone(),
        None => RgbaImage::new(canvas_size, canvas_size),
    };

    let sx = sprite.width();
    let sy = sprite.height();
    let cw = canvas.width();
    let ch = canvas.height();

    if sx > cw || sy > ch {
        warn!(sprite_w = sx, sprite_h = sy, canvas_w = cw, canvas_h = ch, "sprite larger than canvas");
        return sprite.clone();
    }

    let offset_x = (cw - sx) / 2;
    let offset_y = (ch - sy) / 2;

    for y in 0..sy {
        for x in 0..sx {
            let pixel = sprite.get_pixel(x, y);
            let alpha = pixel.0[3];
            if alpha == 255 {
                canvas.put_pixel(offset_x + x, offset_y + y, *pixel);
            } else if alpha > 0 {
                let bg = canvas.get_pixel(offset_x + x, offset_y + y);
                let a = alpha as f32 / 255.0;
                let r = (pixel.0[0] as f32 * a + bg.0[0] as f32 * (1.0 - a)) as u8;
                let g = (pixel.0[1] as f32 * a + bg.0[1] as f32 * (1.0 - a)) as u8;
                let b = (pixel.0[2] as f32 * a + bg.0[2] as f32 * (1.0 - a)) as u8;
                canvas.put_pixel(offset_x + x, offset_y + y, image::Rgba([r, g, b, 255]));
            }
        }
    }

    canvas
}

/// Public API: overlay one sprite centered on another (for turret compositing).
pub fn overlay_sprites(bottom: &RgbaImage, top: &RgbaImage) -> RgbaImage {
    overlay_centered(bottom, top)
}

/// Public API: composite a sprite centered on a canvas with optional background.
pub fn composite_on_bg(sprite: &RgbaImage, canvas_size: u32, background: Option<&RgbaImage>) -> RgbaImage {
    composite_on_canvas(sprite, canvas_size, background)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_direction_path_east_to_west() {
        let path = direction_path(DIR_EAST, DIR_WEST);
        // East (12) → through south → West (4)
        // Clockwise: 12→13→14→15→0→1→2→3→4
        assert_eq!(path.first(), Some(&DIR_EAST));
        assert_eq!(path.last(), Some(&DIR_WEST));
        assert!(path.contains(&0), "should pass through south");
        assert!(path.len() > 2, "should have intermediate steps");
    }

    #[test]
    fn test_direction_path_west_to_east() {
        let path = direction_path(DIR_WEST, DIR_EAST);
        assert_eq!(path.first(), Some(&DIR_WEST));
        assert_eq!(path.last(), Some(&DIR_EAST));
        assert!(path.contains(&0), "should pass through south");
    }

    #[test]
    fn test_direction_path_same() {
        let path = direction_path(DIR_EAST, DIR_EAST);
        assert_eq!(path, vec![DIR_EAST]);
    }
}
