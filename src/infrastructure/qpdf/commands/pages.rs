use std::ffi::OsString;

use super::{flag, os, with_pw, BuildCtx};
use crate::domain::error::{AppError, AppResult};
use crate::domain::operation::Operation;

pub fn build(op: &Operation, ctx: &BuildCtx) -> AppResult<Vec<OsString>> {
    let args = match op {
        Operation::Merge { inputs, output, .. } => merge(inputs, output)?,
        Operation::Split { input, output_dir, per_file, name_template, .. } => {
            split(input, output_dir, *per_file, name_template)?
        }
        Operation::Organize { input, pages, output, .. } | Operation::Extract { input, pages, output, .. } => vec![
            os("--empty"),
            os("--pages"),
            flag("--file", input.display()),
            flag("--range", pages.to_qpdf()),
            os("--"),
            os(output.as_os_str()),
        ],
        Operation::Rotate { input, pages, degrees, output, .. } => rotate(input, pages, *degrees, output)?,
        Operation::Overlay { input, overlay_file, under, from, to, repeat, output, .. } => overlay(input, overlay_file, *under, from, to, repeat, output),
        _ => return Err(AppError::Other("not a page operation".into())),
    };
    Ok(with_pw(ctx, args))
}


fn overlay(
    input: &std::path::Path,
    overlay_file: &std::path::Path,
    under: bool,
    from: &Option<crate::domain::page_range::PageRange>,
    to: &Option<crate::domain::page_range::PageRange>,
    repeat: &Option<crate::domain::page_range::PageRange>,
    output: &std::path::Path,
) -> Vec<OsString> {
    let mut args = vec![
        os(input.as_os_str()),
        os(if under { "--underlay" } else { "--overlay" }),
        flag("--file", overlay_file.display()),
    ];
    if let Some(r) = from {
        args.push(flag("--from", r.to_qpdf()));
    }
    if let Some(r) = to {
        args.push(flag("--to", r.to_qpdf()));
    }
    if let Some(r) = repeat {
        args.push(flag("--repeat", r.to_qpdf()));
    }
    args.push(os("--"));
    args.push(os(output.as_os_str()));
    args
}
fn merge(inputs: &[std::path::PathBuf], output: &std::path::Path) -> AppResult<Vec<OsString>> {
    if inputs.is_empty() {
        return Err(AppError::Other("merge needs at least one input file".into()));
    }
    let mut args = vec![os("--empty"), os("--pages")];
    for input in inputs {
        args.push(flag("--file", input.display()));
    }
    args.push(os("--"));
    args.push(os(output.as_os_str()));
    Ok(args)
}

fn split(
    input: &std::path::Path,
    output_dir: &std::path::Path,
    per_file: u32,
    name_template: &str,
) -> AppResult<Vec<OsString>> {
    if per_file == 0 {
        return Err(AppError::Other("pages per file must be at least 1".into()));
    }
    let template = output_dir.join(name_template);
    Ok(vec![
        os(input.as_os_str()),
        os(format!("--split-pages={per_file}")),
        os(template.as_os_str()),
    ])
}

fn rotate(
    input: &std::path::Path,
    pages: &crate::domain::page_range::PageRange,
    degrees: i32,
    output: &std::path::Path,
) -> AppResult<Vec<OsString>> {
    if !(degrees == 90 || degrees == 180 || degrees == 270 || degrees == -90 || degrees == -180 || degrees == -270) {
        return Err(AppError::Other(format!("rotation must be 90/180/270, got {degrees}")));
    }
    Ok(vec![
        os(input.as_os_str()),
        os(format!("--rotate={degrees:+}:{}", pages.to_qpdf())),
        os(output.as_os_str()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::page_range::PageRange;
    use std::path::PathBuf;

    fn strs(args: &[OsString]) -> Vec<String> {
        args.iter().map(|a| a.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn merge_args() {
        let op = Operation::Merge {
            inputs: vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")],
            output: PathBuf::from("out.pdf"),
            password: None,
        };
        assert_eq!(
            strs(&build(&op, &BuildCtx::default()).unwrap()),
            ["--empty", "--pages", "--file=a.pdf", "--file=b.pdf", "--", "out.pdf"]
        );
    }

    #[test]
    fn organize_and_rotate_args() {
        let org = Operation::Organize {
            input: PathBuf::from("in.pdf"),
            pages: PageRange::parse("3,1-2").unwrap(),
            output: PathBuf::from("out.pdf"),
            password: None,
        };
        assert_eq!(
            strs(&build(&org, &BuildCtx::default()).unwrap()),
            ["--empty", "--pages", "--file=in.pdf", "--range=3,1-2", "--", "out.pdf"]
        );
        let rot = Operation::Rotate {
            input: PathBuf::from("in.pdf"),
            pages: PageRange::parse("").unwrap(),
            degrees: 90,
            output: PathBuf::from("out.pdf"),
            password: None,
        };
        assert_eq!(strs(&build(&rot, &BuildCtx::default()).unwrap()), ["in.pdf", "--rotate=+90:1-z", "out.pdf"]);
    }

    #[test]
    fn password_file_is_prepended_for_page_ops() {
        use crate::infrastructure::qpdf::commands::BuildCtx;
        let ctx = BuildCtx { password_file: Some(PathBuf::from("pw.txt")) };
        let rot = Operation::Rotate {
            input: PathBuf::from("in.pdf"),
            pages: PageRange::parse("").unwrap(),
            degrees: 90,
            output: PathBuf::from("out.pdf"),
            password: Some("s3cret".into()),
        };
        let args = strs(&build(&rot, &ctx).unwrap());
        assert_eq!(args[0], "--password-file=pw.txt");
        assert!(!args.iter().any(|a| a.contains("s3cret")), "password itself must never be in argv: {args:?}");
        // Without a password file the args are unchanged.
        let plain = strs(&build(&rot, &BuildCtx::default()).unwrap());
        assert!(!plain.iter().any(|a| a.contains("password")), "{plain:?}");
    }

    #[test]
    fn split_args() {
        let op = Operation::Split {
            input: PathBuf::from("in.pdf"),
            output_dir: PathBuf::from("pages"),
            per_file: 1,
            name_template: "page-%d.pdf".into(),
            password: None,
        };
        let args = strs(&build(&op, &BuildCtx::default()).unwrap());
        assert_eq!(args[0], "in.pdf");
        assert_eq!(args[1], "--split-pages=1");
        assert!(args[2].ends_with("page-%d.pdf"));
    }
}
