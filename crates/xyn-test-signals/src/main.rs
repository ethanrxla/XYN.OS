use std::{env, fs::File, io::BufReader, path::Path, process::ExitCode};
use xyn_test_signals::{generate, regenerate};

const USAGE: &str = "Usage: xyn-signal [--regenerate] recipe.json output.wav|output.mid";

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1).peekable();
    if args
        .peek()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return Ok(());
    }
    let replay = args.peek().is_some_and(|arg| arg == "--regenerate");
    if replay {
        args.next();
    }
    let recipe = args.next().ok_or(USAGE)?;
    let output = args.next().ok_or(USAGE)?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let input = BufReader::new(File::open(recipe)?);
    if replay {
        regenerate(Path::new(&output), &serde_json::from_reader(input)?)?;
    } else {
        generate(Path::new(&output), &serde_json::from_reader(input)?)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("xyn-signal: {error}");
            ExitCode::FAILURE
        }
    }
}
