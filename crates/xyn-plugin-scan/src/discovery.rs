//! Bounded Linux bundle discovery using directory-relative, no-follow opens.

use std::{
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    os::{
        fd::{AsFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::{Path, PathBuf},
};

use rustix::fs::{Dir, FileType, Mode, OFlags, open, openat};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Format;

pub type ContentHash = [u8; 32];

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_depth: usize,
    pub max_entries: usize,
    pub max_file_bytes: u64,
    pub max_moduleinfo_bytes: u64,
}

#[derive(Debug)]
pub struct Candidate {
    pub path: PathBuf,
    pub bundle: Option<PathBuf>,
    pub format: Format,
    pub hash: ContentHash,
    pub moduleinfo: Option<Value>,
}

#[derive(Debug)]
pub enum Error {
    Depth(PathBuf),
    Entries,
    TooLarge(PathBuf),
    InvalidModuleInfo(PathBuf),
    Io { path: PathBuf, error: io::Error },
}

struct Walker {
    limits: Limits,
    entries: usize,
    found: Vec<Candidate>,
}

fn io_error(path: &Path, error: impl Into<io::Error>) -> Error {
    Error::Io {
        path: path.to_owned(),
        error: error.into(),
    }
}

const DIR_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const FILE_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

/// O(visited entries + bytes hashed + candidates log candidates). Explicit disk I/O.
/// Directory symlinks and symlink candidates are skipped. Depth counts path components below a root.
pub fn discover(roots: &[PathBuf], limits: Limits) -> Result<Vec<Candidate>, Error> {
    let mut walker = Walker {
        limits,
        entries: 0,
        found: Vec::new(),
    };
    for root in roots {
        let fd = open(root, DIR_FLAGS, Mode::empty()).map_err(|error| io_error(root, error))?;
        let canonical = std::fs::canonicalize(root).map_err(|error| io_error(root, error))?;
        if canonical.extension() == Some(OsStr::new("vst3")) {
            walker.walk(fd, &canonical, 0, Some((&canonical, 0)))?;
        } else {
            walker.walk(fd, &canonical, 0, None)?;
        }
    }
    walker.found.sort_by(|a, b| a.path.cmp(&b.path));
    walker.found.dedup_by(|a, b| a.path == b.path);
    Ok(walker.found)
}

impl Walker {
    fn walk(
        &mut self,
        root: OwnedFd,
        path: &Path,
        depth: usize,
        bundle: Option<(&Path, usize)>,
    ) -> Result<(), Error> {
        // An explicit stack avoids recursion and keeps only one open iterator per level.
        let mut stack = vec![(
            path.to_owned(),
            depth,
            bundle.map(|(p, d)| (p.to_owned(), d)),
            Dir::new(root).map_err(|error| io_error(path, error))?,
        )];
        while let [parents @ .., (directory, depth, bundle, stream)] = stack.as_mut_slice() {
            let Some(entry) = stream.next() else {
                stack.pop();
                continue;
            };
            let entry = entry.map_err(|error| io_error(directory, error))?;
            let name = entry.file_name();
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            let path = directory.join(OsStr::from_bytes(name.to_bytes()));
            self.entries = self.entries.checked_add(1).ok_or(Error::Entries)?;
            if self.entries > self.limits.max_entries {
                return Err(Error::Entries);
            }
            let kind = entry.file_type();
            let kind = if kind == FileType::Unknown {
                use rustix::fs::{AtFlags, statat};
                let stat = statat(
                    stream.fd().map_err(|e| io_error(&path, e))?,
                    name,
                    AtFlags::SYMLINK_NOFOLLOW,
                )
                .map_err(|e| io_error(&path, e))?;
                FileType::from_raw_mode(stat.st_mode)
            } else {
                kind
            };
            if kind == FileType::Symlink {
                continue;
            }
            let entry_depth = *depth + 1;
            if entry_depth > self.limits.max_depth {
                return Err(Error::Depth(path));
            }
            if kind == FileType::Directory {
                let next_bundle = if path.extension() == Some(OsStr::new("vst3")) {
                    Some((path.clone(), entry_depth))
                } else {
                    bundle.clone()
                };
                let fd = openat(
                    stream.fd().map_err(|e| io_error(&path, e))?,
                    name,
                    DIR_FLAGS,
                    Mode::empty(),
                )
                .map_err(|e| io_error(&path, e))?;
                let child = Dir::new(fd).map_err(|e| io_error(&path, e))?;
                stack.push((path, entry_depth, next_bundle, child));
                continue;
            }
            if kind != FileType::RegularFile {
                continue;
            }
            let format = if bundle.is_some()
                && path.extension() == Some(OsStr::new("so"))
                && directory.file_name() == Some(OsStr::new("x86_64-linux"))
                && directory.parent().and_then(Path::file_name) == Some(OsStr::new("Contents"))
                && bundle.as_ref().is_some_and(|(_, d)| entry_depth == *d + 3)
            {
                Format::Vst3
            } else if path.extension() == Some(OsStr::new("clap")) && bundle.is_none() {
                Format::Clap
            } else {
                continue;
            };
            let fd = stream.fd().map_err(|e| io_error(&path, e))?;
            let mut module = read_regular(fd, name, &path)?;
            let mut hasher = Sha256::new();
            let mut bytes = [0; 8192];
            let mut remaining = self.limits.max_file_bytes.saturating_add(1);
            loop {
                let allowed = bytes
                    .len()
                    .min(usize::try_from(remaining).unwrap_or(usize::MAX));
                if allowed == 0 {
                    return Err(Error::TooLarge(path));
                }
                let read = module
                    .read(&mut bytes[..allowed])
                    .map_err(|e| io_error(&path, e))?;
                if read == 0 {
                    break;
                }
                remaining -= read as u64;
                hasher.update(&bytes[..read]);
            }
            let binary_hash = hasher.finalize();
            let mut digest = Sha256::new();
            digest.update(binary_hash);
            let moduleinfo = if let Some((root, _)) = bundle {
                let contents = parents
                    .last()
                    .expect("VST3 Contents directory")
                    .3
                    .fd()
                    .map_err(|e| io_error(root, e))?;
                let path = root.join("Contents/moduleinfo.json");
                match read_regular(contents, "moduleinfo.json", &path) {
                    Ok(file) => {
                        let mut bytes = Vec::new();
                        file.take(self.limits.max_moduleinfo_bytes.saturating_add(1))
                            .read_to_end(&mut bytes)
                            .map_err(|e| io_error(&path, e))?;
                        let value = decode_moduleinfo(&bytes, self.limits.max_moduleinfo_bytes)
                            .map_err(|error| match error {
                                ModuleInfoError::TooLarge => Error::TooLarge(path.clone()),
                                ModuleInfoError::Invalid => Error::InvalidModuleInfo(path.clone()),
                            })?;
                        digest.update(&bytes);
                        Some(value)
                    }
                    Err(Error::Io { error, .. }) if error.kind() == io::ErrorKind::NotFound => None,
                    Err(error) => return Err(error),
                }
            } else {
                None
            };
            self.found.push(Candidate {
                path,
                bundle: bundle.as_ref().map(|(path, _)| path.clone()),
                format,
                hash: digest.finalize().into(),
                moduleinfo,
            });
        }
        Ok(())
    }
}

fn read_regular(dir: impl AsFd, name: impl rustix::path::Arg, path: &Path) -> Result<File, Error> {
    let file =
        File::from(openat(dir, name, FILE_FLAGS, Mode::empty()).map_err(|e| io_error(path, e))?);
    if !file.metadata().map_err(|e| io_error(path, e))?.is_file() {
        return Err(io_error(
            path,
            io::Error::new(io::ErrorKind::InvalidData, "expected regular file"),
        ));
    }
    Ok(file)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleInfoError {
    TooLarge,
    Invalid,
}

/// O(bytes), rejected before decoding if the configured byte limit is exceeded.
pub fn decode_moduleinfo(bytes: &[u8], limit: u64) -> Result<Value, ModuleInfoError> {
    if bytes.len() as u64 > limit {
        return Err(ModuleInfoError::TooLarge);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| ModuleInfoError::Invalid)?;
    value
        .is_object()
        .then_some(value)
        .ok_or(ModuleInfoError::Invalid)
}
