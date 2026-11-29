//! Native Unix transport. A frame is a big-endian u32 length followed by UTF-8 JSON.
//! Each connection carries one request and one response.

use std::fs::{self, DirBuilder};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use xyn_protocol::{DecodeError, ErrorCode, MAX_MESSAGE_BYTES, Request, Response, decode_request};

use crate::{EngineControl, Session, project::error};

const IO_TIMEOUT: Duration = Duration::from_secs(3);

/// A per-user listener accessible through a private directory and a mode 0600 socket.
#[derive(Debug)]
pub struct LocalListener {
    listener: UnixListener,
    path: PathBuf,
    identity: (u64, u64),
}

impl LocalListener {
    /// Bind `control.sock` inside a private absolute directory, typically
    /// `$XDG_RUNTIME_DIR/xyn`. An existing socket is left in place.
    pub fn bind(directory: &Path) -> io::Result<Self> {
        if !directory.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "runtime directory must be absolute",
            ));
        }
        match DirBuilder::new().mode(0o700).create(directory) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err),
        }
        let metadata = fs::symlink_metadata(directory)?;
        if !metadata.is_dir() || metadata.mode() & 0o777 != 0o700 {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "runtime directory must be private (0700)",
            ));
        }
        let path = directory.join("control.sock");
        let listener = UnixListener::bind(&path)?;
        let result = fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .and_then(|()| fs::symlink_metadata(&path));
        match result {
            Ok(socket) if socket.uid() == metadata.uid() => Ok(Self {
                listener,
                path,
                identity: (socket.dev(), socket.ino()),
            }),
            result => {
                let _ = fs::remove_file(&path);
                Err(result.err().unwrap_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "socket and runtime directory must have the same owner",
                    )
                }))
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Serve one client on the control thread. Callers can distinguish an accept failure
    /// from a terminated or malformed client and decide whether to keep serving.
    pub fn accept(&self) -> io::Result<UnixStream> {
        self.listener.accept().map(|(stream, _)| stream)
    }
}

impl Drop for LocalListener {
    fn drop(&mut self) {
        if let Ok(metadata) = fs::symlink_metadata(&self.path)
            && metadata.file_type().is_socket()
            && (metadata.dev(), metadata.ino()) == self.identity
        {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// O(frame size) control-thread framing, plus dispatch. Malformed frames get
/// one structured response and the caller can keep accepting clients.
pub fn serve_client<E: EngineControl>(
    mut stream: UnixStream,
    session: &mut Session<E>,
) -> io::Result<()> {
    let frame = match read_frame(&mut stream) {
        Ok(frame) => frame,
        Err(err) => {
            let code = match err.kind() {
                io::ErrorKind::InvalidData => ErrorCode::ResourceLimit,
                io::ErrorKind::UnexpectedEof
                | io::ErrorKind::TimedOut
                | io::ErrorKind::WouldBlock => ErrorCode::InvalidArgument,
                _ => return Err(err),
            };
            let response = session.failed(
                String::new(),
                error(code, "invalid or incomplete request frame"),
            );
            return write_frame(&mut stream, &response);
        }
    };
    let response = match decode_request(&frame) {
        Ok(request) => session.dispatch(request),
        Err(err) => {
            let code = match err {
                DecodeError::TooLarge(_) | DecodeError::StructuralLimit(_) => {
                    ErrorCode::ResourceLimit
                }
                DecodeError::Malformed(_) => ErrorCode::InvalidArgument,
                DecodeError::UnsupportedVersion(_) => ErrorCode::Unsupported,
            };
            session.failed(String::new(), error(code, err.to_string()))
        }
    };
    write_frame(&mut stream, &response)
}

/// Open a local socket and perform a native request.
pub fn call(path: &Path, request: &Request) -> io::Result<Response> {
    let mut stream = UnixStream::connect(path)?;
    write_frame(&mut stream, request)?;
    let response = read_frame(&mut stream)?;
    xyn_protocol::check_response_json_limits(&response).map_err(io::Error::other)?;
    serde_json::from_slice(&response).map_err(io::Error::other)
}

fn read_frame(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    let deadline = Instant::now() + IO_TIMEOUT;
    let mut header = [0; 4];
    read_exact(stream, &mut header, deadline)?;
    let size = u32::from_be_bytes(header) as usize;
    if size > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds size limit",
        ));
    }
    let mut frame = vec![0; size];
    read_exact(stream, &mut frame, deadline)?;
    Ok(frame)
}

fn read_exact(stream: &mut UnixStream, mut buffer: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !buffer.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "frame read timed out",
            ));
        }
        stream.set_read_timeout(Some(remaining))?;
        match stream.read(buffer) {
            Ok(0) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
            Ok(size) => buffer = &mut buffer[size..],
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

fn write_frame(stream: &mut UnixStream, value: &impl Serialize) -> io::Result<()> {
    let frame = serde_json::to_vec(value).map_err(io::Error::other)?;
    if frame.len() > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds size limit",
        ));
    }
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    stream.write_all(&(frame.len() as u32).to_be_bytes())?;
    stream.write_all(&frame)
}
