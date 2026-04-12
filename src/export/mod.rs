use anyhow::{bail, Context, Result};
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

/// Assemble PNG frames into an animated APNG (supports alpha transparency).
pub fn assemble_apng(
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
        "assembling APNG"
    );

    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-framerate",
            &fps.to_string(),
            "-i",
            &input_pattern.to_string_lossy(),
            "-plays",
            "0",
            "-f",
            "apng",
            "-frames:v",
            "600",
            &output_path.to_string_lossy(),
        ])
        .status()
        .context("failed to run ffmpeg — is it installed?")?;

    if !status.success() {
        bail!("ffmpeg exited with status {} for {}", status, output_path.display());
    }

    info!(output = %output_path.display(), "APNG created");
    Ok(())
}

/// Assemble PNG frames into an animated AVIF (opaque, no alpha).
///
/// Uses libsvtav1 encoder. Only works for frames with opaque backgrounds
/// (light/dark variants). For transparency, use `assemble_apng` instead.
pub fn assemble_avif(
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
        "assembling AVIF"
    );

    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-framerate",
            &fps.to_string(),
            "-i",
            &input_pattern.to_string_lossy(),
            "-c:v",
            "libsvtav1",
            "-crf",
            "28",
            "-pix_fmt",
            "yuv420p",
            "-frames:v",
            "600",
            &output_path.to_string_lossy(),
        ])
        .status()
        .context("failed to run ffmpeg — is it installed?")?;

    if !status.success() {
        bail!("ffmpeg exited with status {} for {}", status, output_path.display());
    }

    info!(output = %output_path.display(), "AVIF created");
    Ok(())
}
