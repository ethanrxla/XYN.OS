use std::{env, io, path::PathBuf};

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let socket = args.next().map(PathBuf::from).or_else(|| {
        env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("xyn/control.sock"))
    });
    let Some(socket) = socket.filter(|path| path.is_absolute() && args.next().is_none()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: xyn-control-mcp [absolute-socket-path]",
        ));
    };
    xyn_control::mcp::serve(&socket, io::stdin().lock(), io::stdout().lock())
}
