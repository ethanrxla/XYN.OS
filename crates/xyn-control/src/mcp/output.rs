use std::{
    io::{self, Write},
    os::fd::AsFd,
    time::{Duration, Instant},
};

use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    io::{Errno, write},
};

const OUTPUT_TIMEOUT: Duration = Duration::from_secs(1);

pub(super) struct TimedOutput<F: AsFd> {
    fd: F,
    flags: OFlags,
}

impl<F: AsFd> TimedOutput<F> {
    pub(super) fn new(fd: F) -> io::Result<Self> {
        let flags = fcntl_getfl(&fd)?;
        fcntl_setfl(&fd, flags | OFlags::NONBLOCK)?;
        Ok(Self { fd, flags })
    }
}

impl<F: AsFd> Drop for TimedOutput<F> {
    fn drop(&mut self) {
        let _ = fcntl_setfl(&self.fd, self.flags);
    }
}

impl<F: AsFd> Write for TimedOutput<F> {
    /// O(line bytes) with a single deadline for the entire JSON line.
    fn write(&mut self, mut bytes: &[u8]) -> io::Result<usize> {
        let deadline = Instant::now() + OUTPUT_TIMEOUT;
        let len = bytes.len();
        while !bytes.is_empty() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            match write(&self.fd, bytes) {
                Ok(0) => return Err(io::Error::from(io::ErrorKind::WriteZero)),
                Ok(count) => bytes = &bytes[count..],
                Err(Errno::INTR) => {}
                Err(Errno::AGAIN) => {
                    let mut fd = [PollFd::new(&self.fd, PollFlags::OUT)];
                    let timeout = Timespec::try_from(remaining).map_err(io::Error::other)?;
                    match poll(&mut fd, Some(&timeout)) {
                        Ok(_) | Err(Errno::INTR) => {}
                        Err(err) => return Err(err.into()),
                    }
                }
                Err(err) => return Err(err.into()),
            }
        }
        Ok(len)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
