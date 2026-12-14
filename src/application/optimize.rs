use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::{ObjectStreams, Operation};

/// Parse the optional QPDF compression level field (blank = unset, else 1–9).
pub fn parse_compression_level(text: &str) -> AppResult<Option<u8>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u8>() {
        Ok(n) if (1..=9).contains(&n) => Ok(Some(n)),
        _ => Err(AppError::Other("Compression level must be 1-9 or blank.".into())),
    }
}

/// Parse the optional JPEG quality field (blank = unset, else 0–100).
pub fn parse_jpeg_quality(text: &str) -> AppResult<Option<u8>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u8>() {
        Ok(n) if n <= 100 => Ok(Some(n)),
        _ => Err(AppError::Other("JPEG quality must be 0-100 or blank.".into())),
    }
}

/// DTO returned after a successful optimize.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizeReport {
    pub output: PathBuf,
    pub input_size: Option<u64>,
    pub output_size: Option<u64>,
}

/// Structural optimization (linearize / object streams / stream compression,
/// optional flate recompression and size-guarded JPEG image optimization).
pub fn optimize_pdf(
    engine: &dyn PdfEngine,
    input: &Path,
    output: &Path,
    linearize: bool,
    object_streams: ObjectStreams,
    recompress_flate: bool,
    compression_level: Option<u8>,
    optimize_images: bool,
    jpeg_quality: Option<u8>,
    password: Option<&str>,
) -> AppResult<OptimizeReport> {
    let input_size = std::fs::metadata(input).ok().map(|m| m.len());
    let op = Operation::Optimize {
        input: input.to_path_buf(),
        output: output.to_path_buf(),
        linearize,
        object_streams,
        recompress_flate,
        compression_level,
        optimize_images,
        jpeg_quality,
        password: crate::application::engine::password_arg(password),
    };
    engine.run(&op)?;
    let output_size = std::fs::metadata(output).ok().map(|m| m.len());
    Ok(OptimizeReport { output: output.to_path_buf(), input_size, output_size })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compression_level_range() {
        assert_eq!(parse_compression_level("").unwrap(), None);
        assert_eq!(parse_compression_level(" 9 ").unwrap(), Some(9));
        assert!(parse_compression_level("0").is_err());
        assert!(parse_compression_level("10").is_err());
        assert!(parse_compression_level("abc").is_err());
    }

    #[test]
    fn parses_jpeg_quality_range() {
        assert_eq!(parse_jpeg_quality("").unwrap(), None);
        assert_eq!(parse_jpeg_quality("0").unwrap(), Some(0));
        assert_eq!(parse_jpeg_quality("100").unwrap(), Some(100));
        assert!(parse_jpeg_quality("101").is_err());
        assert!(parse_jpeg_quality("-5").is_err());
    }
}
