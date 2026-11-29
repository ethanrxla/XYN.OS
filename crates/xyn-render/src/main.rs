mod export;

use std::{env, error::Error, ffi::OsString, path::PathBuf, process::ExitCode};

use xyn_media::WavEncoding;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Options {
    plan: PathBuf,
    output: PathBuf,
    encoding: WavEncoding,
    rate: Option<u32>,
    allow_clip: bool,
}

const USAGE: &str =
    "Usage: xyn-render plan.json out.wav [--format 16|24|32] [--rate HZ] [--allow-clip]";

fn argument(value: Option<OsString>) -> Result<String> {
    value
        .and_then(|value| value.into_string().ok())
        .ok_or_else(|| "expected a text option value".into())
}

fn options(mut args: impl Iterator<Item = OsString>) -> Result<Options> {
    let plan = args.next().ok_or(USAGE)?.into();
    let output = args.next().ok_or(USAGE)?.into();
    let mut options = Options {
        plan,
        output,
        encoding: WavEncoding::Int24,
        rate: None,
        allow_clip: false,
    };
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--format") => {
                options.encoding = match argument(args.next())?.as_str() {
                    "16" => WavEncoding::Int16,
                    "24" => WavEncoding::Int24,
                    "32" => WavEncoding::Float32,
                    _ => return Err("WAV format must be 16, 24 or 32 (float)".into()),
                }
            }
            Some("--rate") => options.rate = Some(argument(args.next())?.parse()?),
            Some("--allow-clip") => options.allow_clip = true,
            _ => return Err(format!("unknown option {flag:?}").into()),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).peekable();
    if args
        .peek()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match options(args).and_then(export::run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xyn-render: {error}");
            ExitCode::FAILURE
        }
    }
}
