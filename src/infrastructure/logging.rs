use tracing_subscriber::{fmt, EnvFilter};

/// Initialize logging once at startup. `GPDF_LOG=debug` raises verbosity.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = fmt().with_env_filter(filter).try_init();
}

/// Replace any secret occurrence in `text` — safe to log stderr/args afterwards.
pub fn redact(text: &str, secret: Option<&str>) -> String {
    match secret.filter(|s| !s.is_empty()) {
        Some(s) => text.replace(s, "***"),
        None => text.to_string(),
    }
}
