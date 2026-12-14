pub mod attachments;
pub mod copy_encryption;
pub mod decrypt;
pub mod encrypt;
pub mod extract;
pub mod engine;
pub mod info;
pub mod inspect;
pub mod merge;
pub mod metadata;
pub mod render;
pub mod optimize;
pub mod overlay;
pub mod organize;
pub mod rotate;
pub mod split;
pub mod validate;

pub use attachments::{
    add_attachment, copy_attachments, extract_attachment, list_attachments, AttachmentEntry,
    AttachmentReport,
};
pub use inspect::{qdf_export, run_inspect, QdfReport};
pub use copy_encryption::{copy_encryption, CopyEncryptionReport};
pub use decrypt::{decrypt_pdf, DecryptReport};
pub use extract::{extract_pages, ExtractReport};
pub use overlay::{overlay_pdf, OverlayReport};
pub use optimize::{optimize_pdf, parse_compression_level, parse_jpeg_quality, OptimizeReport};
pub use encrypt::{encrypt_pdf, EncryptReport};
pub use engine::{engine_handle, EngineHandle, PdfEngine, ProcessOutput, ScopedEngine};
pub use info::{get_info, get_info_with_password, get_page_count};
pub use merge::{merge_pdfs, MergeReport};
pub use metadata::{get_metadata, set_page_labels, update_metadata, MetadataReport};
pub use render::{export_pages_as_images, extract_images, extract_text, render_thumbnails, watermark_pdf, RenderReport};
pub use organize::{organize_pdf, OrganizeReport};
pub use rotate::{rotate_pdf, RotateReport};
pub use split::{split_pdf, SplitReport};
pub use validate::validate;
