use crate::application::ProcessOutput;
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;
use crate::infrastructure::logging::redact;

/// Map a finished QPDF run to `Ok(output)` or a typed error.
/// Exit codes (verified against qpdf 12.x): 0 clean, 2 errors, 3 warnings only.
pub fn map_result(op: &Operation, mut out: ProcessOutput) -> AppResult<ProcessOutput> {
    let secrets = op.secrets();
    out.stderr = redact(&out.stderr, &secrets);
    out.stdout = redact(&out.stdout, &secrets);
    match out.exit_code {
        0 | 3 => Ok(out),
        2 => Err(classify(op, &out)),
        code => Err(AppError::QpdfFailed { exit_code: code, details: out.stderr.clone() }),
    }
}

fn classify(op: &Operation, out: &ProcessOutput) -> AppError {
    let s = out.stderr.to_lowercase();
    // qpdf says "invalid password" both when none was given and when the
    // given one is wrong; only the latter is IncorrectPassword.
    if s.contains("invalid password") && op.secrets().is_empty() {
        AppError::PasswordRequired
    } else if s.contains("invalid password") {
        AppError::IncorrectPassword
    } else if s.contains("password required") || s.contains("requires a password") || s.contains("no password given") {
        AppError::PasswordRequired
    } else {
        AppError::QpdfFailed { exit_code: 2, details: out.stderr.clone() }
    }
}

/// Page count from `--json` (`pages` array length); `None` if unparsable.
pub fn page_count(json: &str) -> Option<u32> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("pages")?.as_array().map(|a| a.len() as u32)
}

/// `encrypt.encrypted` flag from `--json`.
pub fn encrypted(json: &str) -> Option<bool> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("encrypt")?.get("encrypted")?.as_bool()
}

/// "PDF Version: 1.7 extension level 8" line from `--check` output.
pub fn pdf_version(check_text: &str) -> Option<String> {
    check_text
        .lines()
        .find_map(|l| l.trim().strip_prefix("PDF Version:"))
        .map(|v| v.trim().to_string())
}

/// Linearized? (--check prints "File is (not) linearized".)
pub fn linearized(check_text: &str) -> Option<bool> {
    if check_text.contains("File is not linearized") {
        Some(false)
    } else if check_text.contains("File is linearized") {
        Some(true)
    } else {
        None
    }
}


/// Permission summary from `--json` `encrypt.capabilities`, e.g.
/// "Printing: full - Copy text: no - Editing: forms".
pub fn capabilities(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let caps = v.get("encrypt")?.get("capabilities")?;
    let b = |k: &str| caps.get(k).and_then(|x| x.as_bool());
    let print = match (b("printhigh"), b("printlow")) {
        (Some(true), _) => "full",
        (_, Some(true)) => "low",
        _ => "none",
    };
    let yesno = |v: Option<bool>| match v { Some(true) => "yes", Some(false) => "no", None => "?" };
    Some(format!(
        "Printing: {print} - Copy/extract: {} - Edit: {} - Annotations: {} - Forms: {}",
        yesno(b("extract")),
        yesno(b("modify")),
        yesno(b("modifyannotations")),
        yesno(b("modifyforms")),
    ))
}

/// Document-info keys shown by the Metadata tool, in display order.
pub const INFO_KEYS: [&str; 8] = [
    "Title", "Author", "Subject", "Keywords", "Creator", "Producer", "CreationDate", "ModDate",
];

fn decode_pdf_string(raw: &str) -> String {
    if let Some(u) = raw.strip_prefix("u:") {
        u.to_string()
    } else if let Some(hex) = raw.strip_prefix("b:") {
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
            .collect();
        if bytes.starts_with(&[0xFE, 0xFF]) {
            let units: Vec<u16> = bytes[2..]
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        }
    } else {
        raw.to_string()
    }
}

/// Existing `/Info` dictionary fields from v2 `--json` output, decoded.
pub fn info_fields_from_json(json: &str) -> Vec<(String, String)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(objs) = v.get("qpdf").and_then(|q| q.get(1)) else { return Vec::new() };
    let Some(info_ref) = objs
        .get("trailer")
        .and_then(|t| t.get("value"))
        .and_then(|t| t.get("/Info"))
        .and_then(|x| x.as_str())
    else {
        return Vec::new();
    };
    let Some(dict) = objs.get(&format!("obj:{info_ref}")).and_then(|o| o.get("value")) else {
        return Vec::new();
    };
    INFO_KEYS
        .iter()
        .filter_map(|k| {
            dict.get(&format!("/{k}"))
                .and_then(|x| x.as_str())
                .map(|raw| (k.to_string(), decode_pdf_string(raw)))
        })
        .collect()
}

/// Build a minimal v2 update JSON applying `fields` to the `/Info`
/// dictionary: empty value deletes the key, others are written `u:`-encoded.
/// Creates a fresh info object (`maxobjectid + 1`) when the file has none.
pub fn build_info_update_json(json: &str, fields: &[(String, String)]) -> AppResult<String> {
    use serde_json::{json, Map, Value};
    let v: Value = serde_json::from_str(json)
        .map_err(|e| AppError::Other(format!("cannot parse QPDF JSON output: {e}")))?;
    let header = v
        .get("qpdf")
        .and_then(|q| q.get(0))
        .cloned()
        .unwrap_or_else(|| json!({"jsonversion": 2, "pdfversion": "1.4"}));
    let max_id = header.get("maxobjectid").and_then(|m| m.as_u64()).unwrap_or(0);
    let objs = v.get("qpdf").and_then(|q| q.get(1)).cloned().unwrap_or(Value::Null);
    let trailer = objs
        .get("trailer")
        .and_then(|t| t.get("value"))
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    let existing_ref = trailer.get("/Info").and_then(|x| x.as_str()).map(str::to_string);
    let mut dict: Map<String, Value> = match &existing_ref {
        Some(r) => objs
            .get(&format!("obj:{r}"))
            .and_then(|o| o.get("value"))
            .and_then(|x| x.as_object())
            .cloned()
            .unwrap_or_default(),
        None => Map::new(),
    };
    for (key, value) in fields {
        let pdf_key = format!("/{key}");
        if value.is_empty() {
            dict.remove(&pdf_key);
        } else {
            dict.insert(pdf_key, Value::String(format!("u:{value}")));
        }
    }
    let info_ref = existing_ref.unwrap_or_else(|| format!("{} 0 R", max_id + 1));
    let mut trailer = trailer.as_object().cloned().unwrap_or_default();
    trailer.insert("/Info".to_string(), Value::String(info_ref.clone()));
    let mut new_objs = Map::new();
    new_objs.insert("trailer".to_string(), json!({"value": trailer}));
    new_objs.insert(format!("obj:{info_ref}"), json!({"value": dict}));
    let out = json!({
        "version": 2,
        "parameters": {"decodelevel": "generalized"},
        "qpdf": [header, new_objs],
    });
    serde_json::to_string(&out).map_err(|e| AppError::Other(format!("cannot build update JSON: {e}")))
}

/// One embedded file from `--verbose --list-attachments` output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentInfo {
    pub key: String,
    pub filename: Option<String>,
    pub description: Option<String>,
}

/// Parse `key -> obj,gen` lines plus indented `description:` / `preferred name:`.
pub fn attachments(text: &str) -> Vec<AttachmentInfo> {
    let mut out: Vec<AttachmentInfo> = Vec::new();
    for line in text.lines() {
        if let Some((key, _)) = line.split_once(" -> ") {
            if !key.starts_with(char::is_whitespace) && !key.is_empty() {
                out.push(AttachmentInfo { key: key.trim().to_string(), filename: None, description: None });
                continue;
            }
        }
        let trimmed = line.trim();
        if let Some(cur) = out.last_mut() {
            if let Some(d) = trimmed.strip_prefix("description:") {
                cur.description = Some(d.trim().to_string());
            } else if let Some(n) = trimmed.strip_prefix("preferred name:") {
                cur.filename = Some(n.trim().to_string());
            }
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn op() -> Operation {
        Operation::Info { input: PathBuf::from("in.pdf"), password: None }
    }

    fn out(code: i32, stderr: &str) -> ProcessOutput {
        ProcessOutput { exit_code: code, stdout: String::new(), stdout_bytes: Vec::new(), stderr: stderr.into() }
    }

    #[test]
    fn exit_codes() {
        assert!(map_result(&op(), out(0, "")).is_ok());
        assert!(map_result(&op(), out(3, "WARNING: x")).is_ok()); // warnings = success w/ diagnostics
        assert!(matches!(map_result(&op(), out(2, "boom")), Err(AppError::QpdfFailed { .. })));
    }

    #[test]
    fn password_errors_classified() {
        // No password supplied with the op -> "required", not "incorrect".
        assert!(matches!(map_result(&op(), out(2, "invalid password")), Err(AppError::PasswordRequired)));
        assert!(matches!(map_result(&op(), out(2, "password required")), Err(AppError::PasswordRequired)));
        let dec = Operation::Decrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            password: "wrong".into(),
            remove_restrictions: false,
        };
        assert!(matches!(map_result(&dec, out(2, "invalid password")), Err(AppError::IncorrectPassword)));
    }

    const INFO_JSON: &str = r#"{"version":2,"qpdf":[{"jsonversion":2,"pdfversion":"1.4","pushedinheritedpageresources":false,"calledgetallpages":true,"maxobjectid":6},{"obj:1 0 R":{"value":{"/Type":"/Catalog"}},"obj:2 0 R":{"value":{"/Title":"u:Old Title","/Author":"u:Ann","/CreationDate":"u:D:20200101000000Z"}},"trailer":{"value":{"/Info":"2 0 R","/Root":"1 0 R","/Size":7}}}]}"#;

    const NO_INFO_JSON: &str = r#"{"version":2,"qpdf":[{"jsonversion":2,"pdfversion":"1.4","pushedinheritedpageresources":false,"calledgetallpages":true,"maxobjectid":6},{"obj:1 0 R":{"value":{"/Type":"/Catalog"}},"trailer":{"value":{"/Root":"1 0 R","/Size":7}}}]}"#;

    #[test]
    fn reads_existing_info_fields_decoded() {
        assert_eq!(
            info_fields_from_json(INFO_JSON),
            vec![
                ("Title".to_string(), "Old Title".to_string()),
                ("Author".to_string(), "Ann".to_string()),
                ("CreationDate".to_string(), "D:20200101000000Z".to_string()),
            ]
        );
        assert!(info_fields_from_json(NO_INFO_JSON).is_empty());
        let utf16 = r#"{"qpdf":[{"jsonversion":2,"maxobjectid":6},{"obj:2 0 R":{"value":{"/Title":"b:FEFF00480069"}},"trailer":{"value":{"/Info":"2 0 R"}}}]}"#;
        assert_eq!(info_fields_from_json(utf16), vec![("Title".to_string(), "Hi".to_string())]);
    }

    #[test]
    fn update_json_merges_deletes_and_encodes_unicode() {
        let upd = build_info_update_json(
            INFO_JSON,
            &[
                ("Title".to_string(), "New".to_string()),
                ("Author".to_string(), String::new()),
                ("Subject".to_string(), "Sub".to_string()),
            ],
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&upd).unwrap();
        let info = &v["qpdf"][1]["obj:2 0 R"]["value"];
        assert_eq!(info["/Title"], "u:New");
        assert_eq!(info["/Subject"], "u:Sub");
        assert!(info.get("/Author").is_none(), "empty value deletes the key");
        assert_eq!(info["/CreationDate"], "u:D:20200101000000Z", "untouched keys preserved");
        assert_eq!(v["qpdf"][1]["trailer"]["value"]["/Info"], "2 0 R");
    }

    #[test]
    fn update_json_creates_info_object_when_absent() {
        let upd = build_info_update_json(NO_INFO_JSON, &[("Title".to_string(), "Made".to_string())]).unwrap();
        let v: serde_json::Value = serde_json::from_str(&upd).unwrap();
        assert_eq!(v["qpdf"][1]["trailer"]["value"]["/Info"], "7 0 R");
        assert_eq!(v["qpdf"][1]["obj:7 0 R"]["value"]["/Title"], "u:Made");
    }

    #[test]
    fn parses_info_fields() {
        let json = r#"{"pages":[{},{}],"encrypt":{"encrypted":true}}"#;
        assert_eq!(page_count(json), Some(2));
        assert_eq!(encrypted(json), Some(true));
        let check = "PDF Version: 1.7 extension level 8\nFile is not linearized\n";
        assert_eq!(pdf_version(check).as_deref(), Some("1.7 extension level 8"));
        assert_eq!(linearized(check), Some(false));
        assert_eq!(linearized("File is linearized\n"), Some(true));
    }
}
