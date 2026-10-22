use std::path::PathBuf;
use std::sync::OnceLock;

/// Optional, user-installed tools we never bundle (LibreOffice alone is
/// several hundred MB) - we detect them on PATH plus the usual install
/// locations and simply hide the formats they'd enable if they're missing.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ToolStatus {
    pub libreoffice: Option<String>,
    pub inkscape: Option<String>,
}

pub fn status() -> ToolStatus {
    ToolStatus {
        libreoffice: libreoffice_path().map(|p| p.to_string_lossy().to_string()),
        inkscape: inkscape_path().map(|p| p.to_string_lossy().to_string()),
    }
}

pub fn libreoffice_path() -> Option<PathBuf> {
    static CACHE: OnceLock<Option<PathBuf>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            find_on_path(&soffice_names()).or_else(|| {
                well_known_paths(&[
                    r"C:\Program Files\LibreOffice\program\soffice.exe",
                    r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
                    "/usr/bin/soffice",
                    "/usr/lib/libreoffice/program/soffice",
                    "/opt/libreoffice/program/soffice",
                ])
            })
        })
        .clone()
}

pub fn inkscape_path() -> Option<PathBuf> {
    static CACHE: OnceLock<Option<PathBuf>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            find_on_path(&inkscape_names()).or_else(|| {
                well_known_paths(&[
                    r"C:\Program Files\Inkscape\bin\inkscape.exe",
                    r"C:\Program Files (x86)\Inkscape\bin\inkscape.exe",
                    "/usr/bin/inkscape",
                    "/snap/bin/inkscape",
                ])
            })
        })
        .clone()
}

fn soffice_names() -> Vec<&'static str> {
    if cfg!(windows) {
        vec!["soffice.exe"]
    } else {
        vec!["soffice"]
    }
}

fn inkscape_names() -> Vec<&'static str> {
    if cfg!(windows) {
        vec!["inkscape.exe"]
    } else {
        vec!["inkscape"]
    }
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn well_known_paths(candidates: &[&str]) -> Option<PathBuf> {
    candidates
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}
