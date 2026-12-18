/// Outcome of a `--check` validation run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub status: ValidationStatus,
    /// Diagnostic lines (qpdf stdout/stderr), for the results list.
    pub messages: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationStatus {
    Clean,
    Warnings,
    Errors,
}
