use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use pdfium_render::prelude::*;

use crate::domain::error::{AppError, AppResult};

/// DTO returned after a render/extract run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderReport {
    pub output: PathBuf,
    pub count: usize,
}

fn pdf_err(e: PdfiumError) -> AppError {
    AppError::Other(format!("Pdfium: {e}"))
}

/// Pdfium permits exactly one library binding per process, so the bound
/// instance is cached and shared by every render/extract run.
static PDFIUM: std::sync::OnceLock<Result<Pdfium, String>> = std::sync::OnceLock::new();

fn get_pdfium() -> AppResult<&'static Pdfium> {
    match PDFIUM.get_or_init(|| bind_pdfium_inner().map_err(|e| e.to_string())) {
        Ok(p) => Ok(p),
        Err(msg) => Err(AppError::Other(msg.clone())),
    }
}

/// Bind Pdfium from the folder next to the executable (the installer ships
/// `pdfium.dll` there), then dev fallbacks, then the system library.
fn bind_pdfium_inner() -> AppResult<Pdfium> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.to_path_buf());
            if let Some(parent) = dir.parent() {
                candidates.push(parent.to_path_buf());
            }
        }
    }
    // Dev fallback: staged payload in the repo (shortcut: only used in dev
    // trees; harmless in production where the exe folder wins first).
    candidates.push(PathBuf::from("installer/payload"));
    for dir in &candidates {
        let name = Pdfium::pdfium_platform_library_name_at_path(dir);
        if Path::new(&name).is_file() {
            if let Ok(bindings) = Pdfium::bind_to_library(&name) {
                return Ok(Pdfium::new(bindings));
            }
        }
    }
    match Pdfium::bind_to_system_library() {
        Ok(bindings) => Ok(Pdfium::new(bindings)),
        Err(e) => Err(AppError::Other(format!(
            "Pdfium library (pdfium.dll) not found next to the app: {e}"
        ))),
    }
}



fn stem_of(input: &Path) -> String {
    input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "document".to_string())
}

/// Render every page to `<stem>-page-N.png` in `output_dir` (width 1600).
pub fn export_pages_as_images(input: &Path, output_dir: &Path, cancel: &AtomicBool, password: Option<&str>) -> AppResult<RenderReport> {
    let pdfium = get_pdfium()?;
    let document = pdfium.load_pdf_from_file(input, password).map_err(pdf_err)?;
    std::fs::create_dir_all(output_dir)
        .map_err(|e| AppError::Other(format!("cannot create output folder: {e}")))?;
    let config = PdfRenderConfig::new().set_target_width(1600).set_maximum_height(2200);
    let stem = stem_of(input);
    let mut count = 0;
    for (index, page) in document.pages().iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let dest = output_dir.join(format!("{stem}-page-{}.png", index + 1));
        page.render_with_config(&config)
            .map_err(pdf_err)?
            .as_image()
            .map_err(pdf_err)?
            .save(&dest)
            .map_err(|e| AppError::Other(format!("cannot save {}: {e}", dest.display())))?;
        count += 1;
    }
    Ok(RenderReport { output: output_dir.to_path_buf(), count })
}

/// Extract all page text into `output_file` (UTF-8 .txt).
pub fn extract_text(input: &Path, output_file: &Path, cancel: &AtomicBool, password: Option<&str>) -> AppResult<RenderReport> {
    let pdfium = get_pdfium()?;
    let document = pdfium.load_pdf_from_file(input, password).map_err(pdf_err)?;
    let mut text = String::new();
    let mut count = 0;
    for (index, page) in document.pages().iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        if index > 0 {
            text.push_str("\n\n");
        }
        text.push_str(&page.text().map_err(pdf_err)?.all());
        count += 1;
    }
    std::fs::write(output_file, text)
        .map_err(|e| AppError::Other(format!("cannot write {}: {e}", output_file.display())))?;
    Ok(RenderReport { output: output_file.to_path_buf(), count })
}

/// Save every embedded raster image to `output_dir` as JPEG.
pub fn extract_images(input: &Path, output_dir: &Path, cancel: &AtomicBool, password: Option<&str>) -> AppResult<RenderReport> {
    let pdfium = get_pdfium()?;
    let document = pdfium.load_pdf_from_file(input, password).map_err(pdf_err)?;
    std::fs::create_dir_all(output_dir)
        .map_err(|e| AppError::Other(format!("cannot create output folder: {e}")))?;
    let stem = stem_of(input);
    let mut count = 0;
    for (page_index, page) in document.pages().iter().enumerate() {
        for (object_index, object) in page.objects().iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }
            if let Some(image) = object.as_image_object() {
                if let Ok(bitmap) = image.get_raw_image() {
                    let dest = output_dir.join(format!("{stem}-p{}-img{}.jpg", page_index + 1, object_index + 1));
                    bitmap
                        .into_rgb8()
                        .save(&dest)
                        .map_err(|e| AppError::Other(format!("cannot save {}: {e}", dest.display())))?;
                    count += 1;
                }
            }
        }
    }
    Ok(RenderReport { output: output_dir.to_path_buf(), count })
}

/// Stamp a rotated, semi-transparent watermark (and optionally page
/// numbers) on every page into a new file.
pub fn watermark_pdf(
    input: &Path,
    output: &Path,
    text: &str,
    page_numbers: bool,
    _cancel: &AtomicBool,
    password: Option<&str>,
) -> AppResult<RenderReport> {
    let pdfium = get_pdfium()?;
    let mut document = pdfium.load_pdf_from_file(input, password).map_err(pdf_err)?;
    let font = document.fonts_mut().helvetica();
    let text = text.to_string();
    document
        .pages()
        .watermark(|group, index, width, height| {
            if page_numbers {
                let mut page_number =
                    PdfPageTextObject::new(&document, format!("Page {}", index + 1), font, PdfPoints::new(14.0))?;
                page_number.set_fill_color(PdfColor::BLACK)?;
                page_number.translate(
                    (width - page_number.width()?) / 2.0,
                    height - page_number.height()?,
                )?;
                group.push(&mut page_number.into())?;
            }
            let mut watermark = PdfPageTextObject::new(&document, text.clone(), font, PdfPoints::new(120.0))?;
            watermark.set_fill_color(PdfColor::BLUE.with_alpha(96))?;
            watermark.rotate_counter_clockwise_degrees(45.0)?;
            watermark.translate(
                (width - watermark.width()?) / 2.0 + PdfPoints::new(60.0),
                (height - watermark.height()?) / 2.0,
            )?;
            group.push(&mut watermark.into())?;
            Ok(())
        })
        .map_err(pdf_err)?;
    let count = document.pages().len().max(0) as usize;
    document.save_to_file(output).map_err(pdf_err)?;
    Ok(RenderReport { output: output.to_path_buf(), count })
}

/// Render up to `count` small page thumbnails (width 240) into
/// `output_dir/page-N.png`, reusing files already rendered there.
/// Returns the paths in page order. Capped at 300 pages.
pub fn render_thumbnails(
    input: &Path,
    count: u32,
    output_dir: &Path,
    cancel: &AtomicBool,
    password: Option<&str>,
) -> AppResult<Vec<PathBuf>> {
    let pdfium = get_pdfium()?;
    let document = pdfium.load_pdf_from_file(input, password).map_err(pdf_err)?;
    std::fs::create_dir_all(output_dir)
        .map_err(|e| AppError::Other(format!("cannot create thumbnail folder: {e}")))?;
    let config = PdfRenderConfig::new().set_target_width(240).set_maximum_height(340);
    let total = (count as usize).min(300);
    let mut out = Vec::new();
    for (index, page) in document.pages().iter().enumerate().take(total) {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let dest = output_dir.join(format!("page-{}.png", index + 1));
        if !dest.exists() {
            page.render_with_config(&config)
                .map_err(pdf_err)?
                .as_image()
                .map_err(pdf_err)?
                .save(&dest)
                .map_err(|e| AppError::Other(format!("cannot save {}: {e}", dest.display())))?;
        }
        out.push(dest);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live test against the staged pdfium.dll + repo sample PDF.
    /// Skips silently when the library is unavailable.
    #[test]
    fn live_render_text_and_images() {
        if get_pdfium().is_err() {
            return;
        }
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("att2.pdf");
        if !src.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("gpdf-render-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cancel = AtomicBool::new(false);

        let txt = dir.join("out.txt");
        let report = extract_text(&src, &txt, &cancel, None).unwrap();
        assert!(report.count >= 1);
        assert!(txt.is_file());

        let imgs = dir.join("pages");
        let report = export_pages_as_images(&src, &imgs, &cancel, None).unwrap();
        assert!(report.count >= 1);
        assert!(imgs.join("att2-page-1.png").is_file());

        let extracted = dir.join("images");
        let report = extract_images(&src, &extracted, &cancel, None).unwrap();
        let _ = report;

        let thumbs = render_thumbnails(&src, 1, &dir.join("thumbs"), &cancel, None).unwrap();
        assert_eq!(thumbs.len(), 1);
        assert!(thumbs[0].is_file());

        let wm_out = dir.join("watermarked.pdf");
        let report = watermark_pdf(&src, &wm_out, "DRAFT", true, &cancel, None).unwrap();
        assert!(report.count >= 1);
        assert!(wm_out.is_file());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
