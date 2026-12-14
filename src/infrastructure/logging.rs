use tracing_subscriber::{fmt, EnvFilter};

/// Initialize logging once at startup. `GPDF_LOG=debug` raises verbosity.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = fmt().with_env_filter(filter).try_init();
}

/// Replace every secret occurrence in `text` — safe to log stderr/args afterwards.
pub fn redact(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for s in secrets.iter().filter(|s| !s.is_empty()) {
        out = out.replace(s, "***");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn redacts_every_secret_and_ignores_empty() {
        assert_eq!(redact("a=open b=owner", &["open", "owner"]), "a=*** b=***");
        assert_eq!(redact("plain", &[]), "plain");
        assert_eq!(redact("plain", &[""]), "plain", "empty secret must not blank the text");
    }
}
