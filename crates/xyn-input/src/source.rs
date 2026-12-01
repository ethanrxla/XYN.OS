use std::{fmt, io};

/// Kernel event time in nanoseconds in the audio callback's monotonic clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputEvent {
    pub time_ns: u64,
    pub code: u16,
    /// Linux EV_KEY value: 0 releases, 1 presses, 2 repeats.
    pub value: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    PermissionDenied,
    Disconnected,
    Overrun,
    InvalidRecord,
    Io(io::ErrorKind),
}

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PermissionDenied => f.write_str("keyboard input permission denied"),
            Self::Disconnected => f.write_str("keyboard disconnected"),
            Self::Overrun => f.write_str("keyboard event queue overrun"),
            Self::InvalidRecord => f.write_str("invalid keyboard input event"),
            Self::Io(kind) => write!(f, "keyboard I/O error: {kind}"),
        }
    }
}

impl std::error::Error for InputError {}

/// A nonblocking source. `PianoInput` calls `read` only after a successful
/// open and closes the source when Piano loses focus or becomes inactive.
pub trait InputSource {
    fn open(&mut self) -> Result<(), InputError>;
    fn read(&mut self) -> Result<Option<InputEvent>, InputError>;
    fn close(&mut self);
}

#[cfg(any(test, all(target_os = "linux", target_pointer_width = "64")))]
mod native {
    use super::{InputError, InputEvent};

    pub(super) const RECORD_BYTES: usize = 24;
    const EV_SYN: u16 = 0;
    const EV_KEY: u16 = 1;
    const SYN_DROPPED: u16 = 3;

    pub(super) fn decode(
        record: [u8; RECORD_BYTES],
        monotonic_offset_ns: i128,
    ) -> Result<Option<InputEvent>, InputError> {
        let (sec, bytes) = record.split_first_chunk::<8>().expect("fixed evdev record");
        let (micros, bytes) = bytes.split_first_chunk::<8>().expect("fixed evdev record");
        let (kind, bytes) = bytes.split_first_chunk::<2>().expect("fixed evdev record");
        let (code, value) = bytes.split_first_chunk::<2>().expect("fixed evdev record");
        let code = u16::from_ne_bytes(*code);
        match u16::from_ne_bytes(*kind) {
            EV_SYN if code == SYN_DROPPED => return Err(InputError::Overrun),
            EV_KEY => {}
            _ => return Ok(None),
        }
        let micros = i64::from_ne_bytes(*micros);
        let value = i32::from_ne_bytes(value.try_into().expect("fixed evdev record"));
        if !(0..1_000_000).contains(&micros) || !(0..=2).contains(&value) {
            return Err(InputError::InvalidRecord);
        }
        let time = i128::from(i64::from_ne_bytes(*sec)) * 1_000_000_000
            + i128::from(micros) * 1000
            + monotonic_offset_ns;
        let time_ns = u64::try_from(time).map_err(|_| InputError::InvalidRecord)?;
        Ok(Some(InputEvent {
            time_ns,
            code,
            value,
        }))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn parses_linux_64_bit_native_records() {
            let mut record = [0; 24];
            record[..8].copy_from_slice(&12_i64.to_ne_bytes());
            record[8..16].copy_from_slice(&345_678_i64.to_ne_bytes());
            record[16..18].copy_from_slice(&1_u16.to_ne_bytes());
            record[18..20].copy_from_slice(&44_u16.to_ne_bytes());
            record[20..].copy_from_slice(&1_i32.to_ne_bytes());
            let key = decode(record, -10_000_000_000).unwrap().unwrap();
            assert_eq!(
                key,
                InputEvent {
                    time_ns: 2_345_678_000,
                    code: 44,
                    value: 1
                }
            );
            record[16..18].copy_from_slice(&0_u16.to_ne_bytes());
            record[18..20].copy_from_slice(&0_u16.to_ne_bytes());
            assert_eq!(decode(record, 0), Ok(None));
            record[18..20].copy_from_slice(&3_u16.to_ne_bytes());
            assert_eq!(decode(record, 0), Err(InputError::Overrun));
            record[16..18].copy_from_slice(&1_u16.to_ne_bytes());
            record[8..16].copy_from_slice(&1_000_000_i64.to_ne_bytes());
            assert_eq!(decode(record, 0), Err(InputError::InvalidRecord));
        }
    }
}

#[cfg(any(
    all(target_os = "linux", target_pointer_width = "64"),
    all(test, unix, target_pointer_width = "64")
))]
mod linux {
    use std::{io, path::PathBuf};

    use rustix::{
        fd::OwnedFd,
        fs::{Mode, OFlags, open},
        io::{Errno, read},
        time::{ClockId, clock_gettime},
    };

    #[cfg(target_os = "linux")]
    use rustix::fd::{AsFd, BorrowedFd};

    use super::{InputError, InputEvent, InputSource, native};

    /// One explicitly selected Linux evdev device. Opens read-only,
    /// nonblocking, without grabbing the keyboard from the desktop.
    #[derive(Debug)]
    pub struct EvdevSource {
        path: PathBuf,
        device: Option<OwnedFd>,
    }

    impl EvdevSource {
        pub fn new(path: impl Into<PathBuf>) -> Self {
            Self {
                path: path.into(),
                device: None,
            }
        }

        #[cfg(target_os = "linux")]
        pub(crate) fn readiness_fd(&self) -> Option<BorrowedFd<'_>> {
            self.device.as_ref().map(AsFd::as_fd)
        }
    }

    fn monotonic_offset_ns() -> i128 {
        fn ns(clock: ClockId) -> i128 {
            let time = clock_gettime(clock);
            i128::from(time.tv_sec) * 1_000_000_000 + i128::from(time.tv_nsec)
        }
        // rustix has no safe EVIOCSCLOCKID wrapper. Bracket the realtime
        // reading with monotonic samples to estimate the current clock offset.
        let before = ns(ClockId::Monotonic);
        let wall = ns(ClockId::Realtime);
        let after = ns(ClockId::Monotonic);
        before + (after - before) / 2 - wall
    }

    fn error(errno: Errno) -> InputError {
        match errno {
            Errno::ACCESS | Errno::PERM => InputError::PermissionDenied,
            Errno::NODEV | Errno::NXIO | Errno::NOENT => InputError::Disconnected,
            errno => InputError::Io(io::Error::from_raw_os_error(errno.raw_os_error()).kind()),
        }
    }

    impl InputSource for EvdevSource {
        fn open(&mut self) -> Result<(), InputError> {
            let fd = open(
                &self.path,
                OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .map_err(error)?;
            self.device = Some(fd);
            Ok(())
        }

        fn read(&mut self) -> Result<Option<InputEvent>, InputError> {
            let Some(fd) = &self.device else {
                return Err(InputError::Disconnected);
            };
            // Bound non-key work even if the device is unusually busy.
            for _ in 0..64 {
                let mut record = [0; native::RECORD_BYTES];
                match read(fd, &mut record) {
                    Ok(native::RECORD_BYTES) => {
                        if let Some(mut key) = native::decode(record, 0)? {
                            let converted = i128::from(key.time_ns) + monotonic_offset_ns();
                            key.time_ns =
                                u64::try_from(converted).map_err(|_| InputError::InvalidRecord)?;
                            return Ok(Some(key));
                        }
                    }
                    Ok(0) => return Err(InputError::Disconnected),
                    Ok(_) => return Err(InputError::InvalidRecord),
                    Err(Errno::AGAIN | Errno::INTR) => return Ok(None),
                    Err(errno) => return Err(error(errno)),
                }
            }
            Ok(None)
        }

        fn close(&mut self) {
            self.device = None;
        }
    }

    #[cfg(test)]
    #[test]
    fn reads_and_closes_a_generated_fd() {
        use std::io::Write as _;

        let mut file = tempfile::NamedTempFile::new().unwrap();
        let wall = clock_gettime(ClockId::Realtime);
        // Generate the 64-bit Linux input_event byte layout.
        file.write_all(&wall.tv_sec.to_ne_bytes()).unwrap();
        file.write_all(&0_i64.to_ne_bytes()).unwrap();
        file.write_all(&1_u16.to_ne_bytes()).unwrap();
        file.write_all(&44_u16.to_ne_bytes()).unwrap();
        file.write_all(&1_i32.to_ne_bytes()).unwrap();
        file.flush().unwrap();

        let mut source = EvdevSource::new(file.path());
        source.open().unwrap();
        let event = source.read().unwrap().unwrap();
        assert_eq!((event.code, event.value), (44, 1));
        assert_eq!(source.read(), Err(InputError::Disconnected));
        source.close();
        assert!(source.device.is_none());
    }
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
pub use linux::EvdevSource;
