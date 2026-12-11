use std::ffi::OsString;

use super::{flag, BuildCtx};
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::{ModifyLevel, ObjectStreams, Operation, PrintLevel};

pub fn build(op: &Operation, ctx: &BuildCtx) -> AppResult<Vec<OsString>> {
    match op {
        Operation::Info { input, .. } => Ok(with_pw(ctx, vec![os_of(input), os("--json")])),
        Operation::Validate { input, .. } => Ok(with_pw(ctx, vec![os_of(input), os("--check")])),
        Operation::Encrypt { input, output, user_pw, owner_pw, permissions } => {
            encrypt(input, output, user_pw, owner_pw, permissions)
        }
        Operation::Decrypt { input, output, .. } => decrypt(input, output, ctx),
        Operation::Optimize { input, output, linearize, object_streams } => {
            optimize(input, output, *linearize, *object_streams)
        }
        _ => Err(AppError::Other("not a transform operation".into())),
    }
}

/// Prepend `--password-file=` when the engine supplied a temp password file.
fn with_pw(ctx: &BuildCtx, mut args: Vec<OsString>) -> Vec<OsString> {
    if let Some(p) = &ctx.password_file {
        let mut out = vec![flag("--password-file", p.display())];
        out.append(&mut args);
        out
    } else {
        args
    }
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
        // qpdf refuses empty owner password unless explicitly allowed.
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
    args.push(os("--"));
    args.push(os_of(input));
    args.push(os_of(output));
    Ok(args)
}

fn decrypt(
    input: &std::path::Path,
    output: &std::path::Path,
    ctx: &BuildCtx,
) -> AppResult<Vec<OsString>> {
    let pw_file = ctx.password_file.as_ref().ok_or_else(|| {
        AppError::Other("decrypt needs a password file (engine internal)".into())
    })?;
    Ok(vec![
        flag("--password-file", pw_file.display()),
        os("--decrypt"),
        os_of(input),
        os_of(output),
    ])
}

fn optimize(
    input: &std::path::Path,
    output: &std::path::Path,
    linearize: bool,
    object_streams: ObjectStreams,
) -> AppResult<Vec<OsString>> {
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
    args.push(os_of(output));
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::operation::Permissions;
    use std::path::PathBuf;

    fn strs(args: &[OsString]) -> Vec<String> {
        args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn encrypt_args() {
        let op = Operation::Encrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            user_pw: "open".into(),
            owner_pw: "own".into(),
            permissions: Permissions {
                print: PrintLevel::Low,
                extract: false,
                modify: ModifyLevel::Form,
                annotate: true,
                form: true,
            },
        };
        let args = strs(&build(&op, &BuildCtx::default()).unwrap());
        assert!(args.contains(&"--encrypt".to_string()));
        assert!(args.contains(&"--user-password=open".to_string()));
        assert!(args.contains(&"--bits=256".to_string()));
        assert!(args.contains(&"--print=low".to_string()));
        assert!(args.contains(&"--extract=n".to_string()));
        assert!(args.contains(&"--modify=form".to_string()));
    }

    #[test]
    fn encrypt_rejects_empty_passwords() {
        let op = Operation::Encrypt {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            user_pw: String::new(),
            owner_pw: String::new(),
            permissions: Permissions {
                print: PrintLevel::Full,
                extract: true,
                modify: ModifyLevel::All,
                annotate: true,
                form: true,
            },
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
        };
        let args = strs(&build(&dec, &ctx).unwrap());
        assert_eq!(args[0], "--password-file=pw.txt");
        assert!(!args.iter().any(|a| a.contains("secret")), "password must not be in argv");

        let opt = Operation::Optimize {
            input: PathBuf::from("in.pdf"),
            output: PathBuf::from("out.pdf"),
            linearize: true,
            object_streams: ObjectStreams::Generate,
        };
        let args = strs(&build(&opt, &BuildCtx::default()).unwrap());
        assert!(args.contains(&"--linearize".to_string()));
        assert!(args.contains(&"--object-streams=generate".to_string()));
    }
}
