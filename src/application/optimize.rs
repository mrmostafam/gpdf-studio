use std::path::{Path, PathBuf};

use crate::application::PdfEngine;
use crate::domain::error::AppResult;
use crate::domain::operation::{ObjectStreams, Operation};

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
    };
    engine.run(&op)?;
    let output_size = std::fs::metadata(output).ok().map(|m| m.len());
    Ok(OptimizeReport { output: output.to_path_buf(), input_size, output_size })
}
