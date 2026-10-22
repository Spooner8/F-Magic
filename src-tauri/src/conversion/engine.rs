use std::path::{Path, PathBuf};

use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

use super::registry::{self, Engine};
use super::tools;
use crate::config::{self, OutputMode};

#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("no conversion route from .{from} to .{to}")]
    NoRoute { from: String, to: String },
    #[error("input file has no extension")]
    MissingExtension,
    #[error("sidecar/tool failed: {0}")]
    ToolFailed(String),
    #[error("required tool not installed")]
    ToolMissing,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Converts `input` to `output_ext`, writing the result next to the
/// original file (same directory, same stem, new extension). Returns the
/// path of the produced file.
pub async fn convert_file(
    app: &AppHandle,
    input: &Path,
    output_ext: &str,
) -> Result<PathBuf, ConvertError> {
    let input_ext = input
        .extension()
        .and_then(|e| e.to_str())
        .ok_or(ConvertError::MissingExtension)?
        .to_string();

    let engine = registry::engine_for(&input_ext, output_ext).ok_or_else(|| ConvertError::NoRoute {
        from: input_ext.clone(),
        to: output_ext.to_string(),
    })?;

    let output = output_path_for(app, input, output_ext);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }

    match engine {
        Engine::Ffmpeg => {
            let mut args = vec![
                "-y".into(),
                "-i".into(),
                input.to_string_lossy().to_string(),
            ];
            if registry::is_image_ext(output_ext) {
                // Without this, ffmpeg's image2 muxer expects a %d sequence
                // pattern and warns on every single-file image output.
                args.push("-update".into());
                args.push("1".into());
            }
            args.push(output.to_string_lossy().to_string());
            run_sidecar(app, "ffmpeg", &args).await?
        }
        Engine::Pandoc => run_sidecar(app, "pandoc", &[
            input.to_string_lossy().to_string(),
            "-o".into(),
            output.to_string_lossy().to_string(),
        ]).await?,
        Engine::Tar => run_system_tar(input, &output, output_ext).await?,
        Engine::LibreOffice => {
            let soffice = tools::libreoffice_path().ok_or(ConvertError::ToolMissing)?;
            let outdir = output.parent().unwrap_or_else(|| Path::new("."));
            let mut args = vec!["--headless".to_string()];
            // A PDF opens in Draw by default, which has no export filter to
            // docx/odt - telling soffice to import it through the Writer PDF
            // filter instead is what makes a Writer-format export possible.
            if input_ext.eq_ignore_ascii_case("pdf") && is_writer_target(output_ext) {
                args.push("--infilter=writer_pdf_import".to_string());
            }
            args.extend([
                "--convert-to".to_string(),
                output_ext.to_string(),
                "--outdir".to_string(),
                outdir.to_string_lossy().to_string(),
                input.to_string_lossy().to_string(),
            ]);
            run_system_binary(&soffice, &args).await?
        }
        Engine::Inkscape => {
            let inkscape = tools::inkscape_path().ok_or(ConvertError::ToolMissing)?;
            run_system_binary(
                &inkscape,
                &[
                    input.to_string_lossy().to_string(),
                    format!("--export-type={output_ext}"),
                    format!("--export-filename={}", output.to_string_lossy()),
                ],
            )
            .await?
        }
    }

    Ok(output)
}

fn is_writer_target(output_ext: &str) -> bool {
    matches!(output_ext.to_lowercase().as_str(), "docx" | "odt" | "doc" | "rtf")
}

fn output_path_for(app: &AppHandle, input: &Path, new_ext: &str) -> PathBuf {
    let sibling = input.with_extension(new_ext);
    let cfg = config::load(app);

    if cfg.output_mode == OutputMode::CustomFolder {
        if let Some(dir) = cfg.custom_output_dir.filter(|d| !d.trim().is_empty()) {
            if let Some(file_name) = sibling.file_name() {
                return PathBuf::from(dir).join(file_name);
            }
        }
    }

    sibling
}

async fn run_sidecar(app: &AppHandle, name: &str, args: &[String]) -> Result<(), ConvertError> {
    let shell = app.shell();
    let command = shell
        .sidecar(name)
        .map_err(|e| ConvertError::ToolFailed(e.to_string()))?
        .args(args);

    let output = command
        .output()
        .await
        .map_err(|e| ConvertError::ToolFailed(e.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(ConvertError::ToolFailed(stderr));
    }

    Ok(())
}

async fn run_system_binary(path: &Path, args: &[String]) -> Result<(), ConvertError> {
    let output = tokio::process::Command::new(path)
        .args(args)
        .output()
        .await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(ConvertError::ToolFailed(stderr));
    }

    Ok(())
}

async fn run_system_tar(input: &Path, output: &Path, output_ext: &str) -> Result<(), ConvertError> {
    // Archive <-> archive conversions go through the OS-provided `tar`,
    // which ships with Windows 10+ and every Linux distro, so no sidecar
    // binary needs to be bundled for this category.
    let extract_dir = std::env::temp_dir().join(format!(
        "f-magic-extract-{}",
        uuid_like_suffix()
    ));
    std::fs::create_dir_all(&extract_dir)?;

    let status = tokio::process::Command::new("tar")
        .arg("-xf")
        .arg(input)
        .arg("-C")
        .arg(&extract_dir)
        .status()
        .await?;
    if !status.success() {
        return Err(ConvertError::ToolFailed("tar extract failed".into()));
    }

    let create_flag = match output_ext {
        "zip" => "-acf", // tar infers zip from the .zip extension via libarchive
        "gz" | "tgz" => "-czf",
        "xz" => "-cJf",
        _ => "-cf",
    };

    let status = tokio::process::Command::new("tar")
        .arg(create_flag)
        .arg(output)
        .arg("-C")
        .arg(&extract_dir)
        .arg(".")
        .status()
        .await?;

    let _ = std::fs::remove_dir_all(&extract_dir);

    if !status.success() {
        return Err(ConvertError::ToolFailed("tar create failed".into()));
    }

    Ok(())
}

fn uuid_like_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}")
}
