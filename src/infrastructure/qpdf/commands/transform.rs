use std::ffi::OsString;

use super::{flag, with_pw, BuildCtx};
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::{InspectKind, ModifyLevel, ObjectStreams, Operation, PrintLevel};

pub fn build(op: &Operation, ctx: &BuildCtx) -> AppResult<Vec<OsString>> {
    match op {
        Operation::Info { input, .. } => Ok(with_pw(ctx, vec![os_of(input), os("--json")])),
        Operation::Validate { input, .. } => Ok(with_pw(ctx, vec![os_of(input), os("--check")])),
        Operation::Encrypt { input, output, user_pw, owner_pw, permissions } => {
            encrypt(input, output, user_pw, owner_pw, permissions)
        }
        Operation::CopyEncryption { input, output, source, source_password } => {
            Ok(copy_encryption(input, output, source, source_password.as_deref()))
        }
        Operation::Decrypt { input, output, remove_restrictions, .. } => {
            decrypt(input, output, *remove_restrictions, ctx)
        }
        Operation::Optimize { input, output, linearize, object_streams, recompress_flate, compression_level, optimize_images, jpeg_quality, .. } => {
            Ok(with_pw(ctx, optimize(input, output, *linearize, *object_streams, *recompress_flate, *compression_level, *optimize_images, *jpeg_quality)))
        }
        Operation::AddAttachment { input, attachment, filename, description, output, .. } => {
            Ok(with_pw(ctx, add_attachment(input, attachment, filename.as_deref(), description.as_deref(), output)))
        }
        Operation::ListAttachments { input, .. } => Ok(with_pw(ctx, vec![os_of(input), os("--verbose"), os("--list-attachments")])),
        Operation::ShowAttachment { input, key, .. } => Ok(with_pw(ctx, vec![os_of(input), flag("--show-attachment", key)])),
        Operation::CopyAttachments { input, source, prefix, output, .. } => {
            Ok(with_pw(ctx, copy_attachments(input, source, prefix.as_deref(), output)))
        }
        Operation::Inspect { input, kind, .. } => Ok(with_pw(ctx, inspect_args(input, kind))),
        Operation::Qdf { input, output, .. } => Ok(with_pw(ctx, vec![os("--qdf"), os_of(input), os_of(output)])),
        Operation::SetPageLabels { input, output, specs, .. } => Ok(with_pw(ctx, set_page_labels(input, output, specs))),
        Operation::UpdateInfo { .. } => Err(AppError::Other("update-info is handled by the engine".into())),
        _ => Err(AppError::Other("not a transform operation".into())),
    }
}

fn copy_attachments(
    input: &std::path::Path,
    source: &std::path::Path,
    prefix: Option<&str>,
    output: &std::path::Path,
) -> Vec<OsString> {
    let mut args = vec![os_of(input), os("--copy-attachments-from"), os_of(source)];
    if let Some(p) = prefix.filter(|s| !s.is_empty()) {
        args.push(flag("--prefix", p));
    }
    args.push(os("--"));
    args.push(os_of(output));
    args
}

fn set_page_labels(input: &std::path::Path, output: &std::path::Path, specs: &[String]) -> Vec<OsString> {
    let mut args = vec![os("--set-page-labels")];
    args.extend(specs.iter().map(|s| os(s.as_str())));
    args.push(os("--"));
    args.push(os_of(input));
    args.push(os_of(output));
    args
}

/// Second step of an info update: apply a prepared v2 update JSON file.
/// `password_file` (when the input is encrypted) is prepended like any
/// other password-bearing op — the password itself never enters argv.
pub fn update_info_args(
    input: &std::path::Path,
    output: &std::path::Path,
    json_file: &std::path::Path,
    password_file: Option<&std::path::Path>,
) -> Vec<OsString> {
    let mut args = Vec::new();
    if let Some(p) = password_file {
        args.push(flag("--password-file", p.display()));
    }
    args.push(os_of(input));
    args.push(flag("--update-from-json", json_file.display()));
    args.push(os_of(output));
    args
}

fn inspect_args(input: &std::path::Path, kind: &InspectKind) -> Vec<OsString> {
    let mut args = vec![os_of(input)];
    match kind {
        InspectKind::Object(id) => args.push(flag("--show-object", id)),
        InspectKind::RawStream(id) => {
            args.push(flag("--show-object", id));
            args.push(os("--raw-stream-data"));
        }
        InspectKind::FilteredStream(id) => {
            args.push(flag("--show-object", id));
            args.push(os("--filtered-stream-data"));
        }
        InspectKind::Pages => args.push(os("--show-pages")),
        InspectKind::Xref => args.push(os("--show-xref")),
        InspectKind::Linearization => args.push(os("--show-linearization")),
        InspectKind::Encryption => args.push(os("--show-encryption")),
    }
    args
}

fn os(s: &str) -> OsString {
    OsString::from(s)
}

fn os_of(p: &std::path::Path) -> OsString {
    p.as_os_str().to_os_string()
}

fn encrypt(
    input: &std::path::Path,
    output: &std::path::Path,
    user_pw: &str,
    owner_pw: &str,
    perms: &crate::domain::operation::Permissions,
) -> AppResult<Vec<OsString>> {
    if user_pw.is_empty() && owner_pw.is_empty() {
        return Err(AppError::Other("encryption needs a user or owner password".into()));
    }
    let mut args = vec![os("--encrypt")];
    if !user_pw.is_empty() {
        args.push(flag("--user-password", user_pw));
    }
    if !owner_pw.is_empty() {
        args.push(flag("--owner-password", owner_pw));
    } else {
        args.push(os("--allow-insecure"));
    }
    args.push(os("--bits=256"));
    args.push(os(match perms.print {
        PrintLevel::None => "--print=none",
        PrintLevel::Low => "--print=low",
        PrintLevel::Full => "--print=full",
    }));
    args.push(flag("--extract", if perms.extract { "y" } else { "n" }));
    args.push(os(match perms.modify {
        ModifyLevel::None => "--modify=none",
        ModifyLevel::Assembly => "--modify=assembly",
        ModifyLevel::Form => "--modify=form",
        ModifyLevel::Annotate => "--modify=annotate",
        ModifyLevel::All => "--modify=all",
    }));
    args.push(flag("--annotate", if perms.annotate { "y" } else { "n" }));
    args.push(flag("--form", if perms.form { "y" } else { "n" }));
    args.push(flag("--accessibility", if perms.accessibility { "y" } else { "n" }));
    args.push(flag("--assemble", if perms.assemble { "y" } else { "n" }));
    args.push(flag("--modify-other", if perms.modify_other { "y" } else { "n" }));
    if perms.cleartext_metadata {
        args.push(os("--cleartext-metadata"));
    }
    args.push(os("--"));
    args.push(os_of(input));
    args.push(os_of(output));
    Ok(args)
}

fn copy_encryption(
    input: &std::path::Path,
    output: &std::path::Path,
    source: &std::path::Path,
    source_password: Option<&str>,
) -> Vec<OsString> {
    let mut args = vec![flag("--copy-encryption", source.display())];
    if let Some(pw) = source_password.filter(|p| !p.is_empty()) {
        args.push(flag("--encryption-file-password", pw));
    }
    args.push(os_of(input));
    args.push(os_of(output));
    args
}

fn decrypt(
    input: &std::path::Path,
    output: &std::path::Path,
    remove_restrictions: bool,
    ctx: &BuildCtx,
) -> AppResult<Vec<OsString>> {
    let pw_file = ctx.password_file.as_ref().ok_or_else(|| {
        AppError::Other("decrypt needs a password file (engine internal)".into())
    })?;
    let mut args = vec![flag("--password-file", pw_file.display()), os("--decrypt")];
    if remove_restrictions {
        args.push(os("--remove-restrictions"));
    }
    args.push(os_of(input));
    args.push(os_of(output));
    Ok(args)
}

fn add_attachment(
    input: &std::path::Path,
    attachment: &std::path::Path,
    filename: Option<&str>,
    description: Option<&str>,
    output: &std::path::Path,
) -> Vec<OsString> {
    let mut args = vec![os_of(input), os("--add-attachment"), os_of(attachment)];
    if let Some(name) = filename.filter(|s| !s.is_empty()) {
        args.push(flag("--filename", name));
    }
    if let Some(desc) = description.filter(|s| !s.is_empty()) {
        args.push(flag("--description", desc));
    }
    args.push(os("--"));
    args.push(os_of(output));
    args
}

fn optimize(
    input: &std::path::Path,
    output: &std::path::Path,
    linearize: bool,
    object_streams: ObjectStreams,
    recompress_flate: bool,
    compression_level: Option<u8>,
    optimize_images: bool,
    jpeg_quality: Option<u8>,
) -> Vec<OsString> {
    let mut args = vec![os_of(input)];
    if linearize {
        args.push(os("--linearize"));
    }
    args.push(os(match object_streams {
        ObjectStreams::Preserve => "--object-streams=preserve",
        ObjectStreams::Disable => "--object-streams=disable",
        ObjectStreams::Generate => "--object-streams=generate",
    }));
    args.push(os("--compress-streams=y"));
    if recompress_flate {
        args.push(os("--recompress-flate"));
    }
    if let Some(level) = compression_level {
        args.push(flag("--compression-level", level));
    }
    if optimize_images {
        args.push(os("--optimize-images"));
        if let Some(q) = jpeg_quality {
            args.push(flag("--jpeg-quality", q));
        }
    }
    args.push(os_of(output));
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::operation::Permissions;
    use std::path::PathBuf;

    fn strs(args: &[OsString]) -> Vec<String> {
        args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    fn perms() -> Permissions {
        Permissions {
            print: PrintLevel::Low,
            extract: false,
            modify: ModifyLevel::Form,
            annotate: true,
            form: true,
            accessibility: true,
            assemble: false,
            modify_other: false,
            cleartext_metadata: false,
        }
    }

    #[test]
    fn encrypt_args() {
        let op = Operation::Encrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            user_pw: "open".into(),
            owner_pw: "own".into(),
            permissions: perms(),
        };
        let args = strs(&build(&op, &BuildCtx::default()).unwrap());
        assert!(args.contains(&"--encrypt".to_string()));
        assert!(args.contains(&"--user-password=open".to_string()));
        assert!(args.contains(&"--bits=256".to_string()));
        assert!(args.contains(&"--print=low".to_string()));
        assert!(args.contains(&"--extract=n".to_string()));
        assert!(args.contains(&"--modify=form".to_string()));
        assert!(args.contains(&"--assemble=n".to_string()));
    }

    #[test]
    fn encrypt_rejects_empty_passwords() {
        let op = Operation::Encrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            user_pw: String::new(),
            owner_pw: String::new(),
            permissions: perms(),
        };
        assert!(build(&op, &BuildCtx::default()).is_err());
    }

    #[test]
    fn decrypt_and_optimize_args() {
        let ctx = BuildCtx { password_file: Some(PathBuf::from("pw.txt")) };
        let dec = Operation::Decrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            password: "secret".into(),
            remove_restrictions: true,
        };
        let args = strs(&build(&dec, &ctx).unwrap());
        assert_eq!(args[0], "--password-file=pw.txt");
        assert!(args.contains(&"--remove-restrictions".to_string()));
        assert!(!args.iter().any(|a| a.contains("secret")), "password must not be in argv");

        let opt = Operation::Optimize {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            linearize: true,
            object_streams: ObjectStreams::Generate,
            recompress_flate: true,
            compression_level: Some(9),
            optimize_images: true,
            jpeg_quality: Some(80),
            password: None,
        };
        let args = strs(&build(&opt, &BuildCtx::default()).unwrap());
        assert!(args.contains(&"--linearize".to_string()));
        // Encrypted input: the password file is prepended, never the password.
        let opt_pw = Operation::Optimize {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            linearize: true,
            object_streams: ObjectStreams::Generate,
            recompress_flate: false,
            compression_level: None,
            optimize_images: false,
            jpeg_quality: None,
            password: Some("s3cret".into()),
        };
        let pw_args = strs(&build(&opt_pw, &ctx).unwrap());
        assert_eq!(pw_args[0], "--password-file=pw.txt");
        assert!(!pw_args.iter().any(|a| a.contains("s3cret")), "password must not be in argv: {pw_args:?}");
        assert!(args.contains(&"--object-streams=generate".to_string()));
        assert!(args.contains(&"--recompress-flate".to_string()));
        assert!(args.contains(&"--compression-level=9".to_string()));
        assert!(args.contains(&"--optimize-images".to_string()));
        assert!(args.contains(&"--jpeg-quality=80".to_string()));
    }

    #[test]
    fn set_page_labels_and_update_info_args() {
        let op = Operation::SetPageLabels {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            specs: vec!["1:r".to_string(), "5:D".to_string()],
            password: None,
        };
        assert_eq!(
            strs(&build(&op, &BuildCtx::default()).unwrap()),
            ["--set-page-labels", "1:r", "5:D", "--", "in.pdf", "out.pdf"]
        );
        // With a password file, labels prepend it (never the password itself).
        let ctx = BuildCtx { password_file: Some(PathBuf::from("pw.txt")) };
        assert_eq!(strs(&build(&op, &ctx).unwrap())[0], "--password-file=pw.txt");
        let args = strs(&update_info_args(
            &PathBuf::from("in.pdf"),
            &PathBuf::from("out.pdf"),
            &PathBuf::from("upd.json"),
            None,
        ));
        assert_eq!(args, ["in.pdf", "--update-from-json=upd.json", "out.pdf"]);
        let args = strs(&update_info_args(
            &PathBuf::from("in.pdf"),
            &PathBuf::from("out.pdf"),
            &PathBuf::from("upd.json"),
            Some(&PathBuf::from("pw.txt")),
        ));
        assert_eq!(args, ["--password-file=pw.txt", "in.pdf", "--update-from-json=upd.json", "out.pdf"]);
    }

    #[test]
    fn inspect_and_copy_attachments_args() {
        let copy = Operation::CopyAttachments {
            input: PathBuf::from("in.pdf"),
            source: PathBuf::from("src.pdf"),
            prefix: Some("x-".into()),
            output: PathBuf::from("out.pdf"),
            password: None,
        };
        let args = strs(&build(&copy, &BuildCtx::default()).unwrap());
        assert_eq!(args, ["in.pdf", "--copy-attachments-from", "src.pdf", "--prefix=x-", "--", "out.pdf"]);

        let insp = Operation::Inspect {
            input: PathBuf::from("in.pdf"),
            password: None,
            kind: InspectKind::RawStream("4,0".into()),
        };
        let args = strs(&build(&insp, &BuildCtx::default()).unwrap());
        assert_eq!(args, ["in.pdf", "--show-object=4,0", "--raw-stream-data"]);

        let qdf = Operation::Qdf {
            input: PathBuf::from("in.pdf"),
            password: None,
            output: PathBuf::from("out.pdf"),
        };
        let args = strs(&build(&qdf, &BuildCtx::default()).unwrap());
        assert_eq!(args[0], "--qdf");
    }

    #[test]
    fn attachment_and_copy_encryption_args() {
        let add = Operation::AddAttachment {
            input: PathBuf::from("in.pdf"),
            attachment: PathBuf::from("note.txt"),
            filename: Some("note.txt".into()),
            description: Some("A note".into()),
            output: PathBuf::from("out.pdf"),
            password: None,
        };
        let args = strs(&build(&add, &BuildCtx::default()).unwrap());
        assert_eq!(args, ["in.pdf", "--add-attachment", "note.txt", "--filename=note.txt", "--description=A note", "--", "out.pdf"]);

        let copy = Operation::CopyEncryption {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            source: PathBuf::from("src.pdf"),
            source_password: Some("pw".into()),
        };
        let args = strs(&build(&copy, &BuildCtx::default()).unwrap());
        assert!(args.contains(&"--copy-encryption=src.pdf".to_string()));
        assert!(args.contains(&"--encryption-file-password=pw".to_string()));
    }
}
