use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lopdf::{Document, Object, ObjectId};
use serde::Serialize;

use crate::conversion::{registry, tools as detected_tools};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileTool {
    MergePdf,
    SplitPdf,
    ImagesToPdf,
    ImagesToCollage,
    MergeDocumentsToPdf,
    RotatePdf,
    ExtractPdfImages,
    CompressPdf,
    RemovePdfPages,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolDescriptor {
    pub tool: FileTool,
    pub label: &'static str,
}

/// Which multi/single-file tools make sense for this exact set of dropped
/// paths. Unlike format conversion, these look at the whole selection, not
/// just one file's extension.
pub fn tools_for(paths: &[PathBuf]) -> Vec<ToolDescriptor> {
    let exts: Vec<String> = paths
        .iter()
        .filter_map(|p| p.extension())
        .filter_map(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .collect();
    if exts.len() != paths.len() {
        return Vec::new(); // some file had no extension at all
    }

    let mut tools = Vec::new();

    if paths.len() >= 2 && exts.iter().all(|e| e == "pdf") {
        tools.push(ToolDescriptor { tool: FileTool::MergePdf, label: "PDFs zusammenführen" });
    }
    if paths.len() == 1 && exts[0] == "pdf" {
        tools.push(ToolDescriptor { tool: FileTool::SplitPdf, label: "PDF in Einzelseiten aufteilen" });
        tools.push(ToolDescriptor { tool: FileTool::RotatePdf, label: "Seiten drehen (90°)" });
        tools.push(ToolDescriptor { tool: FileTool::ExtractPdfImages, label: "Bilder aus PDF extrahieren" });
        tools.push(ToolDescriptor { tool: FileTool::CompressPdf, label: "PDF komprimieren" });
        tools.push(ToolDescriptor { tool: FileTool::RemovePdfPages, label: "Seiten entfernen" });
    }
    if paths.len() >= 2 && exts.iter().all(|e| registry::is_image_ext(e)) {
        tools.push(ToolDescriptor { tool: FileTool::ImagesToPdf, label: "Bilder zu PDF" });
        tools.push(ToolDescriptor { tool: FileTool::ImagesToCollage, label: "Bilder zur Collage" });
    }
    // Word/Excel/PowerPoint docs (optionally mixed with existing PDFs) merged
    // into one PDF: convert each through LibreOffice first, then lopdf-merge
    // the results. Selections that are *already* all-PDF are covered by the
    // plain MergePdf tool above and don't need this (and don't need
    // LibreOffice installed at all).
    if paths.len() >= 2
        && !exts.iter().all(|e| e == "pdf")
        && exts.iter().all(|e| is_office_or_pdf_ext(e))
        && detected_tools::libreoffice_path().is_some()
    {
        tools.push(ToolDescriptor {
            tool: FileTool::MergeDocumentsToPdf,
            label: "Dokumente zu einem PDF zusammenführen",
        });
    }

    tools
}

fn is_office_or_pdf_ext(ext: &str) -> bool {
    matches!(
        ext,
        "pdf" | "docx" | "odt" | "rtf" | "pptx" | "odp" | "xlsx" | "ods" | "csv"
    )
}

#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("pdf error: {0}")]
    Pdf(String),
    #[error("image error: {0}")]
    Image(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("at least one input file is required")]
    NoInput,
    #[error("invalid page spec: {0}")]
    InvalidPageSpec(String),
}

pub fn run(tool: FileTool, paths: &[PathBuf], param: Option<&str>) -> Result<PathBuf, ToolError> {
    match tool {
        FileTool::MergePdf => merge_pdf(paths),
        FileTool::SplitPdf => split_pdf(paths),
        FileTool::ImagesToPdf => images_to_pdf(paths),
        FileTool::ImagesToCollage => images_to_collage(paths),
        FileTool::MergeDocumentsToPdf => merge_documents_to_pdf(paths),
        FileTool::RotatePdf => rotate_pdf(paths, param),
        FileTool::ExtractPdfImages => extract_pdf_images(paths),
        FileTool::CompressPdf => compress_pdf(paths),
        FileTool::RemovePdfPages => remove_pdf_pages(paths, param.unwrap_or("")),
    }
}

fn merge_documents_to_pdf(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    let soffice = detected_tools::libreoffice_path()
        .ok_or_else(|| ToolError::Pdf("LibreOffice nicht gefunden".into()))?;

    let work_dir = std::env::temp_dir().join(format!("f-magic-merge-{}", unique_suffix()));
    std::fs::create_dir_all(&work_dir)?;

    let mut pdf_paths = Vec::with_capacity(paths.len());
    for path in paths {
        let is_pdf = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));

        if is_pdf {
            pdf_paths.push(path.clone());
            continue;
        }

        let status = std::process::Command::new(&soffice)
            .arg("--headless")
            .arg("--convert-to")
            .arg("pdf")
            .arg("--outdir")
            .arg(&work_dir)
            .arg(path)
            .status()?;
        if !status.success() {
            let _ = std::fs::remove_dir_all(&work_dir);
            return Err(ToolError::Pdf(format!(
                "LibreOffice-Konvertierung fehlgeschlagen für {}",
                path.display()
            )));
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("dokument");
        pdf_paths.push(work_dir.join(format!("{stem}.pdf")));
    }

    let result = merge_pdf(&pdf_paths);
    // merge_pdf names its output after whichever path it was handed first,
    // which may be inside work_dir - move the result out (next to the
    // original first input, matching every other tool's placement
    // convention) before that directory gets cleaned up below.
    let moved = result.map(|merged| {
        let final_output = sibling_output(&paths[0], "zusammengefuehrt", "pdf");
        if merged != final_output {
            let _ = std::fs::rename(&merged, &final_output);
        }
        if final_output.exists() {
            final_output
        } else {
            merged
        }
    });
    let _ = std::fs::remove_dir_all(&work_dir);
    moved
}

fn unique_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| format!("{:x}", d.as_nanos()))
        .unwrap_or_default()
}

fn merge_pdf(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    let first = paths.first().ok_or(ToolError::NoInput)?;
    let output = sibling_output(first, "zusammengefuehrt", "pdf");

    let mut max_id = 1u32;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();

    for path in paths {
        let mut doc = Document::load(path).map_err(|e| ToolError::Pdf(e.to_string()))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        documents_pages.extend(
            doc.get_pages()
                .into_values()
                .filter_map(|id| doc.get_object(id).ok().map(|obj| (id, obj.clone()))),
        );
        documents_objects.extend(doc.objects);
    }

    let mut catalog: Option<(ObjectId, lopdf::Dictionary)> = None;
    let mut pages: Option<(ObjectId, lopdf::Dictionary)> = None;

    for (id, object) in &documents_objects {
        match object.type_name().unwrap_or_default() {
            b"Catalog" => {
                if let Ok(dict) = object.as_dict() {
                    catalog = Some((*id, dict.clone()));
                }
            }
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    pages = Some((*id, dict.clone()));
                }
            }
            _ => {}
        }
    }

    let (catalog_id, mut catalog_dict) =
        catalog.ok_or_else(|| ToolError::Pdf("no PDF catalog found".into()))?;
    let (pages_id, mut pages_dict) =
        pages.ok_or_else(|| ToolError::Pdf("no PDF page tree found".into()))?;

    let mut merged = Document::with_version("1.5");

    for (id, object) in documents_objects {
        if id == catalog_id || id == pages_id {
            continue;
        }
        merged.objects.insert(id, object);
    }

    for (id, object) in documents_pages {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", Object::Reference(pages_id));
            merged.objects.insert(id, Object::Dictionary(dict));
        }
    }

    let page_ids: Vec<Object> = merged
        .objects
        .iter()
        .filter(|(_, obj)| matches!(obj.type_name(), Ok(b"Page")))
        .map(|(id, _)| Object::Reference(*id))
        .collect();
    let page_count = page_ids.len() as u32;

    pages_dict.set("Kids", page_ids);
    pages_dict.set("Count", page_count);
    merged.objects.insert(pages_id, Object::Dictionary(pages_dict));

    catalog_dict.set("Pages", Object::Reference(pages_id));
    catalog_dict.remove(b"Outlines");
    merged.objects.insert(catalog_id, Object::Dictionary(catalog_dict));

    merged.trailer.set("Root", Object::Reference(catalog_id));
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.compress();
    merged
        .save(&output)
        .map_err(|e| ToolError::Pdf(e.to_string()))?;

    Ok(output)
}

fn split_pdf(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    let input = paths.first().ok_or(ToolError::NoInput)?;
    let doc = Document::load(input).map_err(|e| ToolError::Pdf(e.to_string()))?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dokument");
    let out_dir = input
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{stem}-seiten"));
    std::fs::create_dir_all(&out_dir)?;

    let catalog_id = doc
        .trailer
        .get(b"Root")
        .ok()
        .and_then(|r| r.as_reference().ok())
        .ok_or_else(|| ToolError::Pdf("no PDF catalog found".into()))?;
    let catalog = doc
        .get_object(catalog_id)
        .map_err(|e| ToolError::Pdf(e.to_string()))?
        .as_dict()
        .map_err(|e| ToolError::Pdf(e.to_string()))?
        .clone();

    for (index, (_, page_id)) in doc.get_pages().into_iter().enumerate() {
        let mut single = Document::with_version("1.5");
        let mut page_object = doc
            .get_object(page_id)
            .map_err(|e| ToolError::Pdf(e.to_string()))?
            .clone();

        for (id, object) in &doc.objects {
            if *id != page_id {
                single.objects.insert(*id, object.clone());
            }
        }

        // `single.new_object_id()` would be unreliable here: we bulk-inserted
        // objects using the *original* document's ids without ever updating
        // `single.max_id`, so it has no idea those ids are taken and can
        // hand out a colliding one. Mint ids manually, safely past every id
        // the source document is known to use.
        let new_pages_id: ObjectId = (doc.max_id + 1, 0);
        let new_catalog_id: ObjectId = (doc.max_id + 2, 0);

        if let Ok(dict) = page_object.as_dict_mut() {
            dict.set("Parent", Object::Reference(new_pages_id));
        }
        single.objects.insert(page_id, page_object);

        let mut pages_dict = lopdf::Dictionary::new();
        pages_dict.set("Type", Object::Name(b"Pages".to_vec()));
        pages_dict.set("Kids", vec![Object::Reference(page_id)]);
        pages_dict.set("Count", 1);
        single.objects.insert(new_pages_id, Object::Dictionary(pages_dict));

        let mut new_catalog = catalog.clone();
        new_catalog.set("Pages", Object::Reference(new_pages_id));
        new_catalog.remove(b"Outlines");
        single
            .objects
            .insert(new_catalog_id, Object::Dictionary(new_catalog));

        single.trailer.set("Root", Object::Reference(new_catalog_id));
        single.max_id = doc.max_id + 2;
        single.renumber_objects();
        single.compress();

        let page_path = out_dir.join(format!("{stem}-{}.pdf", index + 1));
        single
            .save(&page_path)
            .map_err(|e| ToolError::Pdf(e.to_string()))?;
    }

    Ok(out_dir)
}

fn rotate_pdf(paths: &[PathBuf], page_spec: Option<&str>) -> Result<PathBuf, ToolError> {
    let input = paths.first().ok_or(ToolError::NoInput)?;
    let mut doc = Document::load(input).map_err(|e| ToolError::Pdf(e.to_string()))?;

    let pages = doc.get_pages();
    let page_count = pages.len();
    let targets: Vec<ObjectId> = match page_spec.map(str::trim).filter(|s| !s.is_empty()) {
        // No spec (or blank) means "all pages" - the common case, kept as
        // a single click with nothing to type.
        None => pages.into_values().collect(),
        Some(spec) => {
            let numbers = parse_page_ranges(spec, page_count)?;
            if numbers.is_empty() {
                return Err(ToolError::InvalidPageSpec(spec.to_string()));
            }
            numbers.into_iter().filter_map(|n| pages.get(&n).copied()).collect()
        }
    };

    for page_id in targets {
        let current = doc
            .get_object(page_id)
            .ok()
            .and_then(|obj| obj.as_dict().ok())
            .and_then(|dict| dict.get(b"Rotate").ok())
            .and_then(|r| r.as_i64().ok())
            .unwrap_or(0);
        // PDF /Rotate is always a multiple of 90, clockwise, mod 360 - the
        // extra `+ 360) % 360` guards against a (spec-violating but seen in
        // the wild) negative value already stored in the source file.
        let next = ((current + 90) % 360 + 360) % 360;
        if let Ok(dict) = doc.get_object_mut(page_id).and_then(Object::as_dict_mut) {
            dict.set("Rotate", Object::Integer(next));
        }
    }

    doc.compress();
    let output = sibling_output(input, "gedreht", "pdf");
    doc.save(&output).map_err(|e| ToolError::Pdf(e.to_string()))?;
    Ok(output)
}

/// Which raw-pixel layout a FlateDecode image stream's `/ColorSpace` +
/// `/BitsPerComponent` combination decodes to - the two cases this app
/// bothers reconstructing a real image from (anything else, e.g. indexed
/// palettes or 16-bit components, is skipped rather than guessed at).
#[derive(Clone, Copy)]
enum RawPixelFormat {
    Rgb8,
    Gray8,
}

/// Whether `stream` is encoded with the given filter name. Checks via
/// `Stream::filters()` rather than reading `/Filter` as a bare Name, because
/// `/Filter` is just as often a single-element array (e.g. `[/DCTDecode]`)
/// as a plain Name - reading it with `as_name()` directly silently treats
/// that (very common) case as "no filter", which previously made the JPEG
/// recompression path in `compress_pdf` and the JPEG passthrough path in
/// `extract_pdf_images` never trigger for such images.
fn has_filter(stream: &lopdf::Stream, name: &[u8]) -> bool {
    stream.filters().is_ok_and(|names| names.iter().any(|n| *n == name))
}

/// Resolves a `/ColorSpace` value (which may be a direct Name, an indirect
/// reference to one, or an `[/ICCBased <stream>]` array) down to the raw
/// pixel layout it implies, for 8-bit-per-component images. ICCBased is
/// resolved via the referenced stream's `/N` (component count) entry rather
/// than attempting to interpret the embedded ICC profile itself - component
/// count is all that's needed to lay out the raw bytes correctly.
fn resolve_pixel_format(doc: &Document, color_space: &Object, bits: i64) -> Option<RawPixelFormat> {
    if bits != 8 {
        return None;
    }
    let resolved = match color_space {
        Object::Reference(id) => doc.get_object(*id).ok()?,
        other => other,
    };
    if let Ok(name) = resolved.as_name() {
        return match name {
            b"DeviceRGB" => Some(RawPixelFormat::Rgb8),
            b"DeviceGray" => Some(RawPixelFormat::Gray8),
            _ => None,
        };
    }
    let array = resolved.as_array().ok()?;
    if array.first().and_then(|o| o.as_name().ok()) != Some(b"ICCBased") {
        return None;
    }
    let icc_id = array.get(1)?.as_reference().ok()?;
    let icc_stream = doc.get_object(icc_id).ok()?.as_stream().ok()?;
    match icc_stream.dict.get(b"N").ok()?.as_i64().ok()? {
        1 => Some(RawPixelFormat::Gray8),
        3 => Some(RawPixelFormat::Rgb8),
        _ => None,
    }
}

fn raw_pixel_format(doc: &Document, dict: &lopdf::Dictionary) -> Option<RawPixelFormat> {
    let bits = dict.get(b"BitsPerComponent").ok()?.as_i64().ok()?;
    let color_space = dict.get(b"ColorSpace").ok()?;
    resolve_pixel_format(doc, color_space, bits)
}

/// Object IDs of image streams that only exist as the soft mask / stencil
/// mask of *another* image (`/SMask` or `/Mask` pointing at a stream, not a
/// color-key array). These aren't independently meaningful pictures - a
/// soft mask is just a grayscale opacity map for its parent image - so
/// extracting them as if they were standalone photos produces exactly the
/// symptoms users report: extra files that are plain white (fully-opaque
/// masks) or a washed-out black-and-white "ghost" of the real, colored
/// image (partially-transparent masks).
fn masked_image_ids(doc: &Document) -> std::collections::HashSet<ObjectId> {
    doc.objects
        .values()
        .filter_map(|object| object.as_stream().ok())
        .filter(|stream| stream.dict.get(b"Subtype").and_then(|s| s.as_name()).is_ok_and(|s| s == b"Image"))
        .flat_map(|stream| {
            [stream.dict.get(b"SMask"), stream.dict.get(b"Mask")]
                .into_iter()
                .filter_map(|m| m.ok())
                .filter_map(|m| m.as_reference().ok())
        })
        .collect()
}

fn extract_pdf_images(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    let input = paths.first().ok_or(ToolError::NoInput)?;
    let doc = Document::load(input).map_err(|e| ToolError::Pdf(e.to_string()))?;
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dokument");
    let out_dir = input
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{stem}-bilder"));
    std::fs::create_dir_all(&out_dir)?;

    let masked = masked_image_ids(&doc);
    let mut count = 0usize;
    for (id, object) in &doc.objects {
        if masked.contains(id) {
            continue;
        }
        let Ok(stream) = object.as_stream() else { continue };
        let is_image = stream
            .dict
            .get(b"Subtype")
            .and_then(|s| s.as_name())
            .is_ok_and(|s| s == b"Image");
        if !is_image {
            continue;
        }

        if has_filter(stream, b"DCTDecode") {
            // Already a JPEG byte stream - lopdf hands back the raw
            // (still-encoded) bytes via `.content` for streams it
            // doesn't itself know how to decompress, so this is just
            // the original JPEG data as-is.
            count += 1;
            std::fs::write(out_dir.join(format!("{stem}-{count}.jpg")), &stream.content)?;
        } else {
            // Everything else (FlateDecode raw bitmap, or no filter at
            // all) - try to decompress and reinterpret as a plain
            // pixel buffer. Anything with an unsupported colorspace/bit
            // depth, or a filter this app doesn't decode (CCITTFax,
            // JPX, ...), is silently skipped rather than producing a
            // corrupt image.
            let Some(width) = stream.dict.get(b"Width").ok().and_then(|w| w.as_i64().ok()) else { continue };
            let Some(height) = stream.dict.get(b"Height").ok().and_then(|h| h.as_i64().ok()) else { continue };
            let Some(format) = raw_pixel_format(&doc, &stream.dict) else { continue };
            let Ok(data) = stream.decompressed_content() else { continue };

            let (width, height) = (width as u32, height as u32);
            let saved = match format {
                RawPixelFormat::Rgb8 => image::RgbImage::from_raw(width, height, data)
                    .map(|img| img.save(out_dir.join(format!("{stem}-{}.png", count + 1)))),
                RawPixelFormat::Gray8 => image::GrayImage::from_raw(width, height, data)
                    .map(|img| img.save(out_dir.join(format!("{stem}-{}.png", count + 1)))),
            };
            if let Some(Ok(())) = saved {
                count += 1;
            }
        }
    }

    Ok(out_dir)
}

fn compress_pdf(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    let input = paths.first().ok_or(ToolError::NoInput)?;
    let mut doc = Document::load(input).map_err(|e| ToolError::Pdf(e.to_string()))?;

    let image_ids: Vec<ObjectId> = doc
        .objects
        .iter()
        .filter(|(_, object)| {
            object
                .as_stream()
                .ok()
                .is_some_and(|s| s.dict.get(b"Subtype").and_then(|s| s.as_name()).is_ok_and(|s| s == b"Image"))
        })
        .map(|(id, _)| *id)
        .collect();

    for id in image_ids {
        let Some(object) = doc.objects.get(&id) else { continue };
        let Ok(stream) = object.as_stream() else { continue };

        let decoded = if has_filter(stream, b"DCTDecode") {
            image::load_from_memory(&stream.content).ok()
        } else {
            // Raw (uncompressed or FlateDecode-wrapped) bitmap data, not a
            // JPEG - these were previously left completely untouched by
            // compression, which is why PDFs whose images are stored this
            // way (common from scanners and office exporters) came out of
            // "PDF komprimieren" at the exact same byte size as the input.
            // Decode the raw pixels the same way image extraction does and
            // let the JPEG re-encode below shrink them too.
            (|| {
                let width = stream.dict.get(b"Width").ok()?.as_i64().ok()? as u32;
                let height = stream.dict.get(b"Height").ok()?.as_i64().ok()? as u32;
                let format = raw_pixel_format(&doc, &stream.dict)?;
                let data = stream.decompressed_content().ok()?;
                match format {
                    RawPixelFormat::Rgb8 => {
                        image::RgbImage::from_raw(width, height, data).map(image::DynamicImage::ImageRgb8)
                    }
                    RawPixelFormat::Gray8 => {
                        image::GrayImage::from_raw(width, height, data).map(image::DynamicImage::ImageLuma8)
                    }
                }
            })()
        };
        let Some(decoded) = decoded else { continue };
        let was_raw_bitmap = !has_filter(stream, b"DCTDecode");

        let mut recompressed = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut recompressed, 60);
        if encoder.encode_image(&decoded).is_err() {
            continue;
        }
        // Only keep the recompressed version if it actually shrank the
        // stream - a JPEG that's already heavily compressed can grow
        // slightly when re-encoded, which would defeat the point. A raw
        // bitmap re-encoded as JPEG is virtually always smaller, so this
        // still applies in that case too.
        if recompressed.len() < stream.content.len() {
            if let Some(Object::Stream(stream)) = doc.objects.get_mut(&id) {
                // `set_plain_content` strips the Filter key (it's meant for
                // genuinely-raw content) - put DCTDecode back since this is
                // still JPEG data, otherwise `doc.compress()` below would
                // see "no filter" and wrap these already-JPEG bytes in a
                // second, pointless FlateDecode layer, corrupting the image.
                stream.set_plain_content(recompressed);
                stream.dict.set("Filter", Object::Name(b"DCTDecode".to_vec()));
                if was_raw_bitmap {
                    // The original ColorSpace may have been an ICCBased
                    // profile reference that's meaningless (and possibly
                    // dangling once `doc.compress()` drops unused objects)
                    // for the plain JPEG bytes just written - normalize it
                    // to the matching device colorspace instead.
                    let name: &[u8] = match decoded {
                        image::DynamicImage::ImageLuma8(_) => b"DeviceGray",
                        _ => b"DeviceRGB",
                    };
                    stream.dict.set("ColorSpace", Object::Name(name.to_vec()));
                }
            }
        }
    }

    doc.compress();
    let output = sibling_output(input, "komprimiert", "pdf");
    doc.save(&output).map_err(|e| ToolError::Pdf(e.to_string()))?;
    Ok(output)
}

/// Parses a 1-based page spec like `"2,4-6"` into a deduplicated set of
/// 1-based page numbers. Just range expansion + bounds checking - callers
/// decide what an empty or "covers every page" result means for them.
fn parse_page_ranges(spec: &str, page_count: usize) -> Result<std::collections::BTreeSet<u32>, ToolError> {
    let mut numbers = std::collections::BTreeSet::new();

    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (start, end) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let start: u32 = start
            .parse()
            .map_err(|_| ToolError::InvalidPageSpec(spec.to_string()))?;
        let end: u32 = end
            .parse()
            .map_err(|_| ToolError::InvalidPageSpec(spec.to_string()))?;
        if start == 0 || end == 0 || start > end || end as usize > page_count {
            return Err(ToolError::InvalidPageSpec(spec.to_string()));
        }
        numbers.extend(start..=end);
    }

    Ok(numbers)
}

/// Same as `parse_page_ranges`, but for page *removal*: an empty spec or one
/// that covers every page makes no sense here (there'd be nothing, or
/// everything, left), so both are rejected - unlike rotation, where "every
/// page" is the sensible default.
fn parse_page_spec(spec: &str, page_count: usize) -> Result<Vec<u32>, ToolError> {
    let numbers = parse_page_ranges(spec, page_count)?;
    if numbers.is_empty() || numbers.len() >= page_count {
        return Err(ToolError::InvalidPageSpec(spec.to_string()));
    }
    Ok(numbers.into_iter().collect())
}

fn remove_pdf_pages(paths: &[PathBuf], page_spec: &str) -> Result<PathBuf, ToolError> {
    let input = paths.first().ok_or(ToolError::NoInput)?;
    let mut doc = Document::load(input).map_err(|e| ToolError::Pdf(e.to_string()))?;

    let page_count = doc.get_pages().len();
    let to_remove = parse_page_spec(page_spec, page_count)?;
    doc.delete_pages(&to_remove);

    doc.compress();
    let output = sibling_output(input, "gekuerzt", "pdf");
    doc.save(&output).map_err(|e| ToolError::Pdf(e.to_string()))?;
    Ok(output)
}

fn images_to_pdf(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    use printpdf::{Image, ImageTransform, Mm, PdfDocument};

    let first = paths.first().ok_or(ToolError::NoInput)?;
    let output = sibling_output(first, "bilder", "pdf");

    let (doc, page1, layer1) = PdfDocument::new("F-Magic", Mm(210.0), Mm(297.0), "Seite 1");
    let mut current = doc.get_page(page1).get_layer(layer1);

    for (index, path) in paths.iter().enumerate() {
        let dynamic_image = image::open(path).map_err(|e| ToolError::Image(e.to_string()))?;
        let rgb = dynamic_image.to_rgb8();
        let (width, height) = rgb.dimensions();
        let image = Image {
            image: printpdf::ImageXObject {
                width: printpdf::Px(width as usize),
                height: printpdf::Px(height as usize),
                color_space: printpdf::ColorSpace::Rgb,
                bits_per_component: printpdf::ColorBits::Bit8,
                interpolate: true,
                image_data: rgb.into_raw(),
                image_filter: None,
                clipping_bbox: None,
                smask: None,
            },
        };

        if index > 0 {
            let (page, layer) = doc.add_page(Mm(210.0), Mm(297.0), format!("Seite {}", index + 1));
            current = doc.get_page(page).get_layer(layer);
        }

        image.add_to_layer(current.clone(), ImageTransform::default());
    }

    let file = std::fs::File::create(&output)?;
    doc.save(&mut std::io::BufWriter::new(file))
        .map_err(|e| ToolError::Pdf(e.to_string()))?;

    Ok(output)
}

fn images_to_collage(paths: &[PathBuf]) -> Result<PathBuf, ToolError> {
    use image::{imageops, RgbaImage};

    let first = paths.first().ok_or(ToolError::NoInput)?;
    let output = sibling_output(first, "collage", "png");

    let images: Vec<_> = paths
        .iter()
        .map(|p| image::open(p).map_err(|e| ToolError::Image(e.to_string())))
        .collect::<Result<_, _>>()?;

    let cols = (images.len() as f64).sqrt().ceil() as u32;
    let rows = (images.len() as u32).div_ceil(cols);
    let cell = images
        .iter()
        .map(|img| img.width().max(img.height()))
        .max()
        .unwrap_or(256)
        .min(1024);

    let mut canvas = RgbaImage::new(cell * cols, cell * rows);
    for (index, img) in images.iter().enumerate() {
        let thumb = img.resize(cell, cell, imageops::FilterType::Lanczos3);
        let col = (index as u32) % cols;
        let row = (index as u32) / cols;
        let x = col * cell + (cell - thumb.width()) / 2;
        let y = row * cell + (cell - thumb.height()) / 2;
        imageops::overlay(&mut canvas, &thumb, x as i64, y as i64);
    }

    canvas
        .save(&output)
        .map_err(|e| ToolError::Image(e.to_string()))?;
    Ok(output)
}

fn sibling_output(reference: &Path, suffix: &str, ext: &str) -> PathBuf {
    let stem = reference
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("f-magic");
    let dir = reference.parent().unwrap_or_else(|| Path::new("."));
    dir.join(format!("{stem}-{suffix}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir() -> PathBuf {
        PathBuf::from(r"C:\Users\spoon\AppData\Local\Temp\f-magic-pipeline-test")
    }

    #[test]
    fn merge_pdf_combines_page_counts() {
        let dir = test_dir();
        let a = dir.join("page_a.pdf");
        let b = dir.join("page_b.pdf");
        let a_pages = Document::load(&a).unwrap().get_pages().len();
        let b_pages = Document::load(&b).unwrap().get_pages().len();

        let output = merge_pdf(&[a, b]).expect("merge_pdf failed");
        let merged = Document::load(&output).expect("merged pdf failed to re-parse");
        assert_eq!(merged.get_pages().len(), a_pages + b_pages);
    }

    #[test]
    fn split_pdf_produces_one_file_per_page() {
        let dir = test_dir();
        // Build a fresh, self-contained multi-page source instead of relying
        // on another test's output (test execution order isn't guaranteed).
        let a = dir.join("page_a.pdf");
        let b = dir.join("page_b.pdf");
        let source = merge_pdf(&[a, b]).expect("setup merge_pdf failed");
        let expected_pages = Document::load(&source).unwrap().get_pages().len();

        let out_dir = split_pdf(&[source]).expect("split_pdf failed");
        let produced: Vec<_> = std::fs::read_dir(&out_dir)
            .expect("split output dir missing")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(produced.len(), expected_pages);

        for entry in &produced {
            let doc = Document::load(entry.path()).expect("split page failed to re-parse");
            assert_eq!(doc.get_pages().len(), 1);
        }
    }

    #[test]
    fn merge_documents_to_pdf_combines_word_files() {
        let dir = test_dir();
        let a = dir.join("doc_a.docx");
        let b = dir.join("doc_b.docx");
        if detected_tools::libreoffice_path().is_none() {
            eprintln!("skipping: LibreOffice not found on this machine");
            return;
        }
        let output = merge_documents_to_pdf(&[a, b]).expect("merge_documents_to_pdf failed");
        let doc = Document::load(&output).expect("merged pdf failed to re-parse");
        assert!(doc.get_pages().len() >= 2, "expected at least 2 pages, got {}", doc.get_pages().len());
    }

    #[test]
    fn images_to_pdf_has_one_page_per_image() {
        let dir = test_dir();
        let a = dir.join("test.png");
        let b = dir.join("test_blue.png");
        let output = images_to_pdf(&[a, b]).expect("images_to_pdf failed");
        let doc = Document::load(&output).expect("generated pdf failed to re-parse");
        assert_eq!(doc.get_pages().len(), 2);
    }

    #[test]
    fn images_to_collage_produces_readable_image() {
        let dir = test_dir();
        let a = dir.join("test.png");
        let b = dir.join("test_blue.png");
        let output = images_to_collage(&[a, b]).expect("images_to_collage failed");
        let img = image::open(&output).expect("collage failed to re-parse as image");
        assert!(img.width() > 0 && img.height() > 0);
    }

    #[test]
    fn rotate_pdf_advances_rotate_by_90_each_time() {
        let dir = test_dir();
        let source = dir.join("page_a.pdf");

        let once = rotate_pdf(&[source], None).expect("rotate_pdf failed");
        let doc = Document::load(&once).expect("rotated pdf failed to re-parse");
        let page_id = doc.get_pages().into_values().next().expect("no pages");
        let rotate = doc
            .get_object(page_id)
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Rotate")
            .and_then(Object::as_i64)
            .unwrap_or(0);
        assert_eq!(rotate, 90);

        let twice = rotate_pdf(&[once], None).expect("second rotate_pdf failed");
        let doc = Document::load(&twice).expect("twice-rotated pdf failed to re-parse");
        let page_id = doc.get_pages().into_values().next().expect("no pages");
        let rotate = doc
            .get_object(page_id)
            .unwrap()
            .as_dict()
            .unwrap()
            .get(b"Rotate")
            .and_then(Object::as_i64)
            .unwrap_or(0);
        assert_eq!(rotate, 180);
    }

    #[test]
    fn rotate_pdf_with_spec_only_rotates_requested_pages() {
        let dir = test_dir();
        let a = dir.join("page_a.pdf");
        let b = dir.join("page_b.pdf");
        let source = merge_pdf(&[a, b]).expect("setup merge_pdf failed");

        let output = rotate_pdf(&[source], Some("2")).expect("rotate_pdf with spec failed");
        let doc = Document::load(&output).expect("rotated pdf failed to re-parse");
        let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
        assert_eq!(page_ids.len(), 2);

        let rotate_of = |id: ObjectId| {
            doc.get_object(id)
                .unwrap()
                .as_dict()
                .unwrap()
                .get(b"Rotate")
                .and_then(Object::as_i64)
                .unwrap_or(0)
        };
        assert_eq!(rotate_of(page_ids[0]), 0, "page 1 should be untouched");
        assert_eq!(rotate_of(page_ids[1]), 90, "page 2 should be rotated");
    }

    #[test]
    fn extract_pdf_images_recovers_embedded_images() {
        let dir = test_dir();
        let a = dir.join("test.png");
        let b = dir.join("test_blue.png");
        let source = images_to_pdf(&[a, b]).expect("setup images_to_pdf failed");

        let out_dir = extract_pdf_images(&[source]).expect("extract_pdf_images failed");
        let produced: Vec<_> = std::fs::read_dir(&out_dir)
            .expect("extract output dir missing")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(produced.len(), 2, "expected 2 extracted images, found {}", produced.len());

        for entry in &produced {
            let img = image::open(entry.path()).expect("extracted file failed to re-parse as image");
            assert!(img.width() > 0 && img.height() > 0);
        }
    }

    #[test]
    fn extract_pdf_images_skips_soft_masks() {
        use lopdf::{dictionary, Stream};

        // A color JPEG with an attached soft mask (as PDFs produce for
        // transparent/anti-aliased images) - only the color image should be
        // extracted; the grayscale SMask is not an independent picture.
        let rgb = image::RgbImage::from_fn(64, 64, |x, y| {
            image::Rgb([(x * 4 % 256) as u8, (y * 4 % 256) as u8, 128])
        });
        let mut jpeg_bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_bytes, 90)
            .encode_image(&image::DynamicImage::ImageRgb8(rgb))
            .expect("failed to build synthetic test jpeg");

        let mut doc = Document::with_version("1.5");
        let mask_data = vec![255u8; 64 * 64];
        let mask_id = doc.add_object(Object::Stream(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => 64,
                "Height" => 64,
                "ColorSpace" => "DeviceGray",
                "BitsPerComponent" => 8,
            },
            mask_data,
        )));
        let image_dict = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => 64,
            "Height" => 64,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
            "SMask" => Object::Reference(mask_id),
        };
        doc.add_object(Object::Stream(Stream::new(image_dict, jpeg_bytes)));

        let dir = test_dir();
        let input = dir.join("smask_test_input.pdf");
        doc.save(&input).expect("failed to save synthetic test pdf");

        let out_dir = extract_pdf_images(&[input]).expect("extract_pdf_images failed");
        let produced: Vec<_> = std::fs::read_dir(&out_dir)
            .expect("extract output dir missing")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(
            produced.len(),
            1,
            "expected only the color image to be extracted, not its soft mask; found {}",
            produced.len()
        );
    }

    #[test]
    fn compress_pdf_shrinks_a_raw_bitmap_image_stream() {
        use lopdf::{dictionary, Stream};

        // A raw (uncompressed) RGB bitmap, as produced by scanners/office
        // exporters that don't use DCTDecode - previously `compress_pdf`
        // left these completely untouched, which is why users saw identical
        // file sizes before/after "PDF komprimieren".
        let rgb = image::RgbImage::from_fn(256, 256, |x, y| {
            image::Rgb([(x * 3 % 256) as u8, (y * 5 % 256) as u8, ((x + y) % 256) as u8])
        });
        let raw_bytes = rgb.into_raw();

        let mut doc = Document::with_version("1.5");
        let image_dict = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => 256,
            "Height" => 256,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
        };
        doc.add_object(Object::Stream(Stream::new(image_dict, raw_bytes)));

        let dir = test_dir();
        let input = dir.join("compress_raw_test_input.pdf");
        doc.save(&input).expect("failed to save synthetic test pdf");

        let original_size = std::fs::metadata(&input).unwrap().len();
        let output = compress_pdf(&[input]).expect("compress_pdf failed");
        let compressed_size = std::fs::metadata(&output).unwrap().len();
        assert!(
            compressed_size < original_size,
            "expected compression to shrink the raw-bitmap file: {original_size} -> {compressed_size}"
        );

        let reloaded = Document::load(&output).expect("compressed pdf failed to re-parse");
        let image_object = reloaded
            .objects
            .values()
            .find(|o| o.as_stream().is_ok_and(|s| s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Image")))
            .expect("no image object survived compression");
        let stream = image_object.as_stream().unwrap();
        assert_eq!(stream.dict.get(b"Filter").and_then(Object::as_name).unwrap(), b"DCTDecode");
        image::load_from_memory(&stream.content).expect("recompressed stream is not valid jpeg data");
    }

    #[test]
    fn compress_pdf_shrinks_a_jpeg_heavy_image_stream() {
        use lopdf::{dictionary, Stream};

        // A high-quality synthetic JPEG with enough detail that recompressing
        // at a lower quality has real room to shrink it.
        let rgb = image::RgbImage::from_fn(256, 256, |x, y| {
            image::Rgb([(x * 3 % 256) as u8, (y * 5 % 256) as u8, ((x + y) % 256) as u8])
        });
        let mut jpeg_bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg_bytes, 100)
            .encode_image(&image::DynamicImage::ImageRgb8(rgb))
            .expect("failed to build synthetic test jpeg");

        let mut doc = Document::with_version("1.5");
        let image_dict = dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => 256,
            "Height" => 256,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        };
        doc.add_object(Object::Stream(Stream::new(image_dict, jpeg_bytes)));

        let dir = test_dir();
        let input = dir.join("compress_test_input.pdf");
        doc.save(&input).expect("failed to save synthetic test pdf");

        let original_size = std::fs::metadata(&input).unwrap().len();
        let output = compress_pdf(&[input]).expect("compress_pdf failed");
        let compressed_size = std::fs::metadata(&output).unwrap().len();
        assert!(
            compressed_size < original_size,
            "expected compression to shrink the file: {original_size} -> {compressed_size}"
        );

        // The recompressed stream must still be readable as an image - i.e.
        // compress_pdf must not have let `Document::compress()` wrap the
        // already-JPEG bytes in a second FlateDecode layer.
        let reloaded = Document::load(&output).expect("compressed pdf failed to re-parse");
        let image_object = reloaded
            .objects
            .values()
            .find(|o| o.as_stream().is_ok_and(|s| s.dict.get(b"Subtype").and_then(Object::as_name).is_ok_and(|n| n == b"Image")))
            .expect("no image object survived compression");
        let stream = image_object.as_stream().unwrap();
        assert_eq!(stream.dict.get(b"Filter").and_then(Object::as_name).unwrap(), b"DCTDecode");
        image::load_from_memory(&stream.content).expect("recompressed stream is not valid jpeg data");
    }

    #[test]
    fn parse_page_spec_expands_ranges_and_rejects_bad_input() {
        assert_eq!(parse_page_spec("2", 5).unwrap(), vec![2]);
        assert_eq!(parse_page_spec("2,4-6", 6).unwrap(), vec![2, 4, 5, 6]);
        assert_eq!(parse_page_spec("1-2,2,3", 5).unwrap(), vec![1, 2, 3]);
        assert!(parse_page_spec("0", 5).is_err());
        assert!(parse_page_spec("6", 5).is_err());
        assert!(parse_page_spec("3-1", 5).is_err());
        assert!(parse_page_spec("1-5", 5).is_err(), "removing every page should be rejected");
        assert!(parse_page_spec("abc", 5).is_err());
    }

    #[test]
    fn remove_pdf_pages_drops_the_requested_pages() {
        let dir = test_dir();
        let a = dir.join("page_a.pdf");
        let b = dir.join("page_b.pdf");
        let source = merge_pdf(&[a, b]).expect("setup merge_pdf failed");
        let original_pages = Document::load(&source).unwrap().get_pages().len();
        assert!(original_pages >= 2, "fixture needs at least 2 pages");

        let output = remove_pdf_pages(&[source], "1").expect("remove_pdf_pages failed");
        let doc = Document::load(&output).expect("trimmed pdf failed to re-parse");
        assert_eq!(doc.get_pages().len(), original_pages - 1);
    }
}
