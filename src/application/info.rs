use std::path::Path;

use crate::domain::error::{AppError, AppResult};
use crate::domain::info::PdfInfo;
use crate::domain::operation::Operation;
use crate::infrastructure::qpdf::parse;

/// Page count only (single `--json` run, no `--check`) for range previews.
/// `password` unlocks encrypted inputs; without it they report `None`.
pub fn get_page_count(engine: &dyn crate::application::PdfEngine, path: &Path, password: Option<&str>) -> AppResult<Option<u32>> {
    let pw = password.filter(|p| !p.is_empty()).map(str::to_string);
    let op = Operation::Info { input: path.to_path_buf(), password: pw };
    let out = engine.run(&op)?;
    Ok(parse::page_count(&out.stdout))
}

pub fn get_info(engine: &dyn crate::application::PdfEngine, path: &Path) -> AppResult<PdfInfo> {
    get_info_with_password(engine, path, None)
}

/// Gather `PdfInfo`, optionally supplying `password` for encrypted files.
/// Without a password, encrypted files report `encrypted: true` with the
/// remaining fields unknown, instead of failing. A wrong password is an error.
pub fn get_info_with_password(
    engine: &dyn crate::application::PdfEngine,
    path: &Path,
    password: Option<&str>,
) -> AppResult<PdfInfo> {
    let file_size = std::fs::metadata(path).ok().map(|m| m.len());
    let pw = password.filter(|p| !p.is_empty()).map(str::to_string);
    let info_op = Operation::Info { input: path.to_path_buf(), password: pw.clone() };
    let json = match engine.run(&info_op) {
        Ok(out) => out.stdout,
        Err(AppError::PasswordRequired) => {
            return Ok(PdfInfo {
                page_count: None,
                pdf_version: None,
                encrypted: true,
                linearized: None,
                file_size,
                capabilities: None,
            });
        }
        Err(e) => return Err(e),
    };
    let check_op = Operation::Validate { input: path.to_path_buf(), password: pw };
    let check_text = engine
        .run(&check_op)
        .map(|out| format!("{}{}", out.stdout, out.stderr))
        .unwrap_or_default();
    Ok(PdfInfo {
        page_count: parse::page_count(&json),
        pdf_version: parse::pdf_version(&check_text),
        encrypted: parse::encrypted(&json).unwrap_or(false),
        linearized: parse::linearized(&check_text),
        file_size,
        capabilities: parse::capabilities(&json),
    })
}
