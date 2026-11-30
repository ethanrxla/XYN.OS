//! A stand-in control service for the shell, until the real one (`xynd`) exists: a control session with an
//! engine that plays nothing, seeded with the mockup's demo project, served on the control socket the way
//! `xyn_control::unix` serves one, so that the shell and the `xyn` command line can both reach it.
//!
//! Usage: `xyn-spike-control-service [DIRECTORY]`. The socket is `control.sock` in DIRECTORY, by default
//! `$XDG_RUNTIME_DIR/xyn`, where the `xyn` command line looks for it.

use std::path::PathBuf;

use xyn_control::unix::LocalListener;
use xyn_spike_shell_core::desk::Desk;
use xyn_spike_shell_core::mixer::seed;

fn main() {
    let directory = match std::env::args_os().nth(1) {
        Some(directory) => PathBuf::from(directory),
        None => match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(runtime) => PathBuf::from(runtime).join("xyn"),
            None => {
                eprintln!("set XDG_RUNTIME_DIR or name a directory for the socket");
                std::process::exit(2);
            }
        },
    };
    let mut desk = Desk::new();
    seed(&mut desk);
    if let Err(why) = desk.begin_here() {
        eprintln!("could not start the project: {}", why.message);
        std::process::exit(1);
    }
    let listener = match LocalListener::bind(&directory) {
        Ok(listener) => listener,
        Err(why) => {
            eprintln!(
                "could not open the socket in {}: {why}",
                directory.display()
            );
            std::process::exit(1);
        }
    };
    println!("serving {}", listener.path().display());
    let why = desk.serve(&listener);
    eprintln!("the socket failed: {why}");
    std::process::exit(1);
}
