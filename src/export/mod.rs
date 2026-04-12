use anyhow::{Context, Result, bail};
use image::RgbaImage;
use std::path::Path;
use std::process::Command;
use tracing::{debug, info};

/// Export a sequence of RGBA frames as individual PNGs in the given directory.
pub fn export_frames_as_png(
    frames: &[RgbaImage],
    output_dir: &Path,
    name: &str,
) -> Result<Vec<String>> {
    std::fs::create_dir_all(output_dir)
        .with_context(|| format!("failed to create output dir: {}", output_dir.display()))?;

    let mut paths = Vec::with_capacity(frames.len());

    for (i, frame) in frames.iter().enumerate() {
        let filename = format!("{name}_{i:04}.png");
        let path = output_dir.join(&filename);
        frame
            .save(&path)
            .with_context(|| format!("failed to save frame: {}", path.display()))?;
        paths.push(filename);
        debug!(frame = i, path = %path.display(), "saved PNG frame");
    }

    info!(count = frames.len(), dir = %output_dir.display(), "exported PNG frames");
    Ok(paths)
}

/// Assemble PNG frames into an animated image using ffmpeg.
///
/// Produces APNG (animated PNG) which supports RGBA transparency and is
/// universally supported by modern browsers. Falls back gracefully.
pub fn assemble_animated(
    frames_dir: &Path,
    name: &str,
    output_path: &Path,
    fps: u32,
) -> Result<()> {
    let input_pattern = frames_dir.join(format!("{name}_%04d.png"));

    info!(
        input = %input_pattern.display(),
        output = %output_path.display(),
        fps,
        "assembling animated image"
    );

    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-framerate",
            &fps.to_string(),
            "-i",
            &input_pattern.to_string_lossy(),
            "-plays",
            "0", // loop forever
            "-f",
            "apng",
            "-frames:v",
            "600",
            &output_path.to_string_lossy(),
        ])
        .status()
        .context("failed to run ffmpeg — is it installed?")?;

    if !status.success() {
        bail!(
            "ffmpeg exited with status {} for {}",
            status,
            output_path.display()
        );
    }

    info!(output = %output_path.display(), "animated image created");
    Ok(())
}
