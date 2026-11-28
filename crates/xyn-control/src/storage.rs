//! Control-thread project storage with descriptor-relative, symlink-free lookup.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, open, openat, renameat, statat, unlinkat};
use rustix::io::Errno;
use xyn_protocol::MAX_MESSAGE_BYTES;

const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);
const TEMP_PREFIX: &str = ".xyn-save-";

/// Host-supplied storage accessed only by the control thread. Implementations
/// must enforce their project root and publish replacements atomically.
pub trait ProjectStore: std::fmt::Debug + Send {
    fn read(&mut self, path: &str) -> io::Result<Vec<u8>>;
    fn write_atomic(&mut self, path: &str, bytes: &[u8]) -> io::Result<()>;
}

/// The allowed project root is held open for the lifetime of the store.
#[derive(Debug)]
pub struct RootedProjectStore {
    root: File,
}

impl RootedProjectStore {
    /// Open an existing host-selected directory. Clients cannot change the root.
    pub fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: open(root, DIRECTORY, Mode::empty())?.into(),
        })
    }

    /// O(path length) traversal, opening each component without following links.
    fn parent<'a>(&self, path: &'a str) -> io::Result<(File, &'a str)> {
        validate_path(path)?;
        let mut folder = self.root.try_clone()?;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                return Ok((folder, part));
            }
            folder = openat(&folder, part, DIRECTORY, Mode::empty())
                .map_err(path_error)?
                .into();
        }
        unreachable!("validated path has at least one component")
    }

    /// O(path length + bytes written). The destination remains intact until rename.
    fn publish(
        &self,
        path: &str,
        bytes: &[u8],
        before_rename: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        if bytes.len() > MAX_MESSAGE_BYTES {
            return Err(oversized());
        }
        let (dir, name) = self.parent(path)?;
        match statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile => {}
            Ok(_) => return Err(untrusted_path()),
            Err(Errno::NOENT) => {}
            Err(err) => return Err(path_error(err)),
        }

        let (mut temp, mut file) = TemporaryFile::create(&dir)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        before_rename()?;
        renameat(&dir, temp.name.as_str(), &dir, name)?;
        temp.published = true;
        dir.sync_all()
    }
}

impl ProjectStore for RootedProjectStore {
    /// O(path length + file size) with a one MiB read limit.
    fn read(&mut self, path: &str) -> io::Result<Vec<u8>> {
        let (dir, name) = self.parent(path)?;
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = File::from(openat(&dir, name, flags, Mode::empty()).map_err(path_error)?);
        if !file.metadata()?.is_file() {
            return Err(untrusted_path());
        }
        let mut bytes = Vec::new();
        file.take(MAX_MESSAGE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_MESSAGE_BYTES {
            return Err(oversized());
        }
        Ok(bytes)
    }

    fn write_atomic(&mut self, path: &str, bytes: &[u8]) -> io::Result<()> {
        self.publish(path, bytes, || Ok(()))
    }
}

pub(crate) fn validate_path(path: &str) -> io::Result<()> {
    if path.contains('\0')
        || path
            .split('/')
            .any(|part| matches!(part, "" | "." | "..") || part.starts_with(TEMP_PREFIX))
    {
        return Err(untrusted_path());
    }
    Ok(())
}

fn path_error(err: Errno) -> io::Error {
    if matches!(err, Errno::LOOP | Errno::NOTDIR) {
        untrusted_path()
    } else {
        err.into()
    }
}

fn untrusted_path() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "expected a relative project path with no symlinks or traversal",
    )
}

fn oversized() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "project file exceeds size limit",
    )
}

struct TemporaryFile<'a> {
    directory: &'a File,
    name: String,
    published: bool,
}

impl<'a> TemporaryFile<'a> {
    fn create(directory: &'a File) -> io::Result<(Self, File)> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC;
        for _ in 0..32 {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("{TEMP_PREFIX}{}-{serial}", std::process::id());
            match openat(directory, name.as_str(), flags, Mode::RUSR | Mode::WUSR) {
                Ok(file) => {
                    return Ok((
                        Self {
                            directory,
                            name,
                            published: false,
                        },
                        file.into(),
                    ));
                }
                Err(Errno::EXIST) => continue,
                Err(err) => return Err(err.into()),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not reserve a temporary project file",
        ))
    }
}

impl Drop for TemporaryFile<'_> {
    fn drop(&mut self) {
        if !self.published {
            let _ = unlinkat(self.directory, self.name.as_str(), AtFlags::empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn interruption_after_temp_sync_preserves_the_previous_file() {
        let root = std::env::temp_dir().join(format!("xyn-save-crash-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut store = RootedProjectStore::new(&root).unwrap();
        let previous = b"{\"schemaVersion\":1,\"project\":{\"tracks\":{},\"routes\":{}}}";
        store.write_atomic("project.json", previous).unwrap();

        let interrupted = store.publish("project.json", b"replacement", || {
            let temp = fs::read_dir(&root)
                .unwrap()
                .map(|entry| entry.unwrap())
                .find(|entry| entry.file_name().to_string_lossy().starts_with(TEMP_PREFIX))
                .expect("synced temporary file exists");
            assert_eq!(fs::read(temp.path()).unwrap(), b"replacement");
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "simulated interruption before rename",
            ))
        });
        assert_eq!(interrupted.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert_eq!(store.read("project.json").unwrap(), previous);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_file(root.join("project.json")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
