use std::env;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

mod temp;

use temp::TempFile;

#[derive(Debug, PartialEq, Eq)]
struct Args {
    keep: bool,
    command: Option<String>,
    contents: Option<String>,
    prefix: String,
    dir: Option<PathBuf>,
    show_path: bool,
}

fn parse_args(argv: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = Args {
        keep: false,
        command: None,
        contents: None,
        prefix: "tmpf".to_string(),
        dir: None,
        show_path: false,
    };
    let mut iter = argv.into_iter();
    let _program = iter.next();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--keep" => args.keep = true,
            "--path" => args.show_path = true,
            "--command" => {
                args.command = Some(iter.next().ok_or_else(|| "--command needs a value".to_string())?)
            }
            "--contents" => {
                args.contents = Some(iter.next().ok_or_else(|| "--contents needs a value".to_string())?)
            }
            "--prefix" => {
                args.prefix = iter.next().ok_or_else(|| "--prefix needs a value".to_string())?
            }
            "--dir" => {
                args.dir = Some(PathBuf::from(
                    iter.next().ok_or_else(|| "--dir needs a value".to_string())?,
                ))
            }
            "--help" | "-h" => return Err(help_text()),
            other if other.starts_with('-') => return Err(format!("unknown option: {other}")),
            other => return Err(format!("unexpected argument: {other}")),
        }
    }
    if args.prefix.is_empty() {
        return Err("--prefix cannot be empty".to_string());
    }
    Ok(args)
}

fn help_text() -> String {
    "usage: tmpf [--keep] [--command CMD] [--contents TEXT] [--prefix NAME] [--dir DIR] [--path]. Creates a temp file with an exclusive lock marker, writes optional contents, and runs CMD with the file path appended. The file is removed on exit unless --keep is set.".to_string()
}

fn run(args: Args) -> Result<ExitCode, String> {
    let mut temp = TempFile::create(args.dir.as_deref(), &args.prefix)
        .map_err(|e| format!("create temp file: {e}"))?;
    let bytes = match args.contents {
        Some(text) => text.into_bytes(),
        None => {
            let mut buf = Vec::new();
            io::stdin()
                .read_to_end(&mut buf)
                .map_err(|e| format!("read stdin: {e}"))?;
            buf
        }
    };
    if !bytes.is_empty() {
        temp.write_all(&bytes)
            .map_err(|e| format!("write temp file: {e}"))?;
    }
    if args.keep {
        temp.keep();
    }
    let path = temp.path().to_path_buf();
    if args.show_path {
        println!("{}", path.display());
    }
    match args.command {
        Some(command) => run_command(&command, &path),
        None => {
            println!("{}", path.display());
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn run_command(command: &str, path: &std::path::Path) -> Result<ExitCode, String> {
    let mut parts = command.split_whitespace();
    let program = parts
        .next()
        .ok_or_else(|| "--command cannot be empty".to_string())?;
    let mut child = Command::new(program);
    child.args(parts);
    child.arg(path);
    let status = child
        .status()
        .map_err(|e| format!("run {program}: {e}"))?;
    Ok(ExitCode::from(status.code().unwrap_or(1) as u8))
}

fn main() -> ExitCode {
    let args = match parse_args(env::args()) {
        Ok(args) => args,
        Err(message) => {
            if message.starts_with("usage:") {
                print!("{message}");
            } else {
                eprintln!("tmpf: {message}");
            }
            return ExitCode::from(2);
        }
    };
    match run(args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("tmpf: {message}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        std::iter::once("tmpf".to_string())
            .chain(items.iter().map(|s| s.to_string()))
            .collect()
    }

    #[test]
    fn defaults_are_safe() {
        let args = parse_args(argv(&[])).unwrap();
        assert!(!args.keep);
        assert_eq!(args.prefix, "tmpf");
        assert!(args.command.is_none());
    }

    #[test]
    fn parses_command_and_keep() {
        let args = parse_args(argv(&["--keep", "--command", "cat"])).unwrap();
        assert!(args.keep);
        assert_eq!(args.command.as_deref(), Some("cat"));
    }

    #[test]
    fn rejects_unknown_options() {
        assert!(parse_args(argv(&["--bogus"])).is_err());
    }
}
