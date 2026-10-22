use serde::Serialize;

use super::tools;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Ffmpeg,
    Pandoc,
    Tar,
    LibreOffice,
    Inkscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequiredTool {
    None,
    LibreOffice,
    Inkscape,
}

impl RequiredTool {
    fn available(self) -> bool {
        match self {
            RequiredTool::None => true,
            RequiredTool::LibreOffice => tools::libreoffice_path().is_some(),
            RequiredTool::Inkscape => tools::inkscape_path().is_some(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FormatTarget {
    pub extension: &'static str,
    pub label: &'static str,
}

struct Route {
    input_exts: &'static [&'static str],
    output: FormatTarget,
    engine: Engine,
    requires: RequiredTool,
}

// Image + audio/video formats go through ffmpeg, which covers both.
// Document/markup formats go through pandoc. Archive formats go through
// the OS-provided `tar` binary (present on Windows 10+ and all Linux).
const ROUTES: &[Route] = &[
    // --- images ---
    img("png"), img("jpg"), img("jpeg"), img("webp"), img("bmp"), img("tiff"), img("gif"),
    // --- audio ---
    av("mp3"), av("wav"), av("flac"), av("ogg"), av("aac"), av("m4a"),
    // --- video ---
    av("mp4"), av("mkv"), av("webm"), av("mov"), av("avi"), av("gif"),
    // --- documents / markup (pandoc) ---
    doc("md", "Markdown"),
    doc("html", "HTML"),
    doc("docx", "Word (docx)"),
    doc("odt", "OpenDocument Text"),
    doc("rtf", "Rich Text"),
    doc("epub", "EPUB"),
    doc("tex", "LaTeX"),
    doc("txt", "Plain Text"),
    // --- office documents (optional, needs a system LibreOffice install) ---
    word("pdf", "PDF"), word("docx", "Word (docx)"), word("odt", "OpenDocument Text"),
    sheet("pdf", "PDF"), sheet("xlsx", "Excel (xlsx)"), sheet("ods", "OpenDocument Sheet"), sheet("csv", "CSV"),
    slide("pdf", "PDF"), slide("pptx", "PowerPoint (pptx)"), slide("odp", "OpenDocument Presentation"),
    // --- vector graphics (optional, needs a system Inkscape install) ---
    svg("png", "PNG"), svg("pdf", "PDF"), svg("eps", "EPS"),
    raster_to_svg(),
    // --- PDF as input (optional tools) ---
    pdf_to_office("docx", "Word (docx)"), pdf_to_office("odt", "OpenDocument Text"),
    pdf_to_image("png", "PNG (erste Seite)"), pdf_to_image("svg", "SVG (erste Seite)"),
];

const fn img(ext: &'static str) -> Route {
    Route {
        input_exts: image_exts(),
        output: FormatTarget { extension: ext, label: ext },
        engine: Engine::Ffmpeg,
        requires: RequiredTool::None,
    }
}

const fn av(ext: &'static str) -> Route {
    Route {
        input_exts: av_exts(),
        output: FormatTarget { extension: ext, label: ext },
        engine: Engine::Ffmpeg,
        requires: RequiredTool::None,
    }
}

const fn doc(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: doc_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::Pandoc,
        requires: RequiredTool::None,
    }
}

const fn word(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: word_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::LibreOffice,
        requires: RequiredTool::LibreOffice,
    }
}

const fn sheet(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: sheet_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::LibreOffice,
        requires: RequiredTool::LibreOffice,
    }
}

const fn slide(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: slide_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::LibreOffice,
        requires: RequiredTool::LibreOffice,
    }
}

const fn svg(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: svg_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::Inkscape,
        requires: RequiredTool::Inkscape,
    }
}

// Raster -> SVG doesn't vectorize anything (that needs a tracing algorithm
// Inkscape's CLI doesn't expose) - it wraps the bitmap in an <image> element
// inside an SVG document, which is still a genuinely useful "give me a .svg
// container for this" conversion.
// LibreOffice's PDF import filter can pull basic text/layout back into an
// editable document - quality varies a lot with how the PDF was produced
// (a text-based PDF converts reasonably, a scanned one won't), but it's a
// real, commonly wanted conversion, so it's worth exposing with that caveat
// left to the user to discover rather than silently omitting it.
const fn pdf_to_office(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: pdf_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::LibreOffice,
        requires: RequiredTool::LibreOffice,
    }
}

// Renders just the first page - Inkscape's CLI doesn't do multi-page PDF
// export in one pass, so a multi-page source just gives you page 1.
const fn pdf_to_image(ext: &'static str, label: &'static str) -> Route {
    Route {
        input_exts: pdf_exts(),
        output: FormatTarget { extension: ext, label },
        engine: Engine::Inkscape,
        requires: RequiredTool::Inkscape,
    }
}

const fn pdf_exts() -> &'static [&'static str] {
    &["pdf"]
}

const fn raster_to_svg() -> Route {
    Route {
        input_exts: image_exts(),
        output: FormatTarget { extension: "svg", label: "SVG (eingebettet)" },
        engine: Engine::Inkscape,
        requires: RequiredTool::Inkscape,
    }
}

const fn image_exts() -> &'static [&'static str] {
    &["png", "jpg", "jpeg", "webp", "bmp", "tiff", "gif"]
}

const fn av_exts() -> &'static [&'static str] {
    &[
        "mp3", "wav", "flac", "ogg", "aac", "m4a", "mp4", "mkv", "webm", "mov", "avi",
    ]
}

const fn doc_exts() -> &'static [&'static str] {
    &["md", "html", "htm", "docx", "odt", "rtf", "epub", "tex", "txt"]
}

const fn word_exts() -> &'static [&'static str] {
    &["docx", "odt", "rtf"]
}

const fn sheet_exts() -> &'static [&'static str] {
    &["xlsx", "ods", "csv"]
}

const fn slide_exts() -> &'static [&'static str] {
    &["pptx", "odp"]
}

const fn svg_exts() -> &'static [&'static str] {
    &["svg"]
}

const ARCHIVE_EXTS: &[&str] = &["zip", "tar", "gz", "tgz", "xz"];

pub fn is_image_ext(ext: &str) -> bool {
    image_exts().contains(&ext.to_lowercase().as_str())
}

/// Returns the list of formats `input_ext` can be converted *to*.
pub fn targets_for(input_ext: &str) -> Vec<FormatTarget> {
    let ext = input_ext.to_lowercase();

    if ARCHIVE_EXTS.contains(&ext.as_str()) {
        return ARCHIVE_EXTS
            .iter()
            .filter(|e| **e != ext)
            .map(|e| FormatTarget { extension: e, label: e })
            .collect();
    }

    ROUTES
        .iter()
        .filter(|r| {
            r.input_exts.contains(&ext.as_str())
                && r.output.extension != ext
                && r.requires.available()
        })
        .map(|r| r.output.clone())
        .collect()
}

/// Resolves which engine should perform `input_ext -> output_ext`.
pub fn engine_for(input_ext: &str, output_ext: &str) -> Option<Engine> {
    let input_ext = input_ext.to_lowercase();
    let output_ext = output_ext.to_lowercase();

    if ARCHIVE_EXTS.contains(&input_ext.as_str()) && ARCHIVE_EXTS.contains(&output_ext.as_str()) {
        return Some(Engine::Tar);
    }

    ROUTES
        .iter()
        .find(|r| {
            r.input_exts.contains(&input_ext.as_str())
                && r.output.extension == output_ext
                && r.requires.available()
        })
        .map(|r| r.engine)
}
