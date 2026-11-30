//! A stand-in control service for the shell, until the real one (`xynd`) exists: a control session with an
//! engine that plays nothing, seeded with the mockup's demo project, served on the control socket the way
//! `xyn_control::unix` serves one, so that the shell and the `xyn` command line can both reach it.
//!
//! Usage: `xyn-spike-control-service [DIRECTORY]`. The socket is `control.sock` in DIRECTORY, by default
//! `$XDG_RUNTIME_DIR/xyn`, where the `xyn` command line looks for it.
//!
//! A service stopped with Ctrl+C leaves its socket behind. On the next start a socket that no service answers is
//! taken for such a one and removed; a socket that a service answers is left alone, and this one does not start.

use std::io;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use xyn_control::unix::LocalListener;
use xyn_spike_shell_core::desk::Desk;
use xyn_spike_shell_core::mixer::seed;

fn main() -> ExitCode {
    let directory = match std::env::args_os().nth(1) {
        Some(directory) => PathBuf::from(directory),
        None => match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(runtime) => PathBuf::from(runtime).join("xyn"),
            None => {
                eprintln!("set XDG_RUNTIME_DIR or name a directory for the socket");
                return ExitCode::from(2);
            }
        },
    };
    if let Err(why) = clear_stale(&directory.join("control.sock")) {
        eprintln!("{why}");
        return ExitCode::FAILURE;
    }
    let mut desk = Desk::new();
    seed(&mut desk);
    if let Err(why) = desk.begin_here() {
        eprintln!("could not start the project: {}", why.message);
        return ExitCode::FAILURE;
    }
    let listener = match LocalListener::bind(&directory) {
        Ok(listener) => listener,
        Err(why) => {
            eprintln!(
                "could not open the socket in {}: {why}",
                directory.display()
            );
            return ExitCode::FAILURE;
        }
    };
    println!("serving {}", listener.path().display());
    let why = desk.serve(&listener);
    eprintln!("the socket failed: {why}");
    // Returning, not exiting, lets the listener remove its socket.
    ExitCode::FAILURE
}

/// Removes a socket left by a service that is gone; refuses if a service answers on it.
fn clear_stale(socket: &Path) -> io::Result<()> {
    let Ok(metadata) = std::fs::symlink_metadata(socket) else {
        return Ok(());
    };
    if !metadata.file_type().is_socket() {
        return Err(io::Error::other(format!(
            "{} is there and is not a socket",
            socket.display()
        )));
    }
    match UnixStream::connect(socket) {
        Ok(_) => Err(io::Error::other(format!(
            "a service already answers on {}",
            socket.display()
        ))),
        Err(why) if why.kind() == io::ErrorKind::ConnectionRefused => {
            eprintln!(
                "removing {}, left by a service that is gone",
                socket.display()
            );
            std::fs::remove_file(socket)
        }
        Err(why) => Err(why),
    }
}
