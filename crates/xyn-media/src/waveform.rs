use std::fs::{self, File, Metadata};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::audio;
use crate::{AssetHash, AudioFormat, AudioInfo, AudioSpec, Error, MAX_CHANNELS, hash_reader};

const VERSION: u32 = 1;
const MAGIC: &[u8; 4] = b"XYNW";
const HEADER_BYTES: usize = 64;
const PEAK_BYTES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Zoom {
    Frames256,
    Frames1024,
    Frames4096,
}

impl Zoom {
    pub const ALL: [Self; 3] = [Self::Frames256, Self::Frames1024, Self::Frames4096];

    pub const fn frames(self) -> u64 {
        match self {
            Self::Frames256 => 256,
            Self::Frames1024 => 1024,
            Self::Frames4096 => 4096,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Peak {
    pub min: f32,
    pub max: f32,
}

impl Peak {
    const EMPTY: Self = Self {
        min: f32::INFINITY,
        max: f32::NEG_INFINITY,
    };

    fn include(&mut self, value: f32) {
        self.min = self.min.min(value);
        self.max = self.max.max(value);
    }
}

/// A random-access handle to a complete cache file. Holding it open keeps its
/// contents stable if another importer atomically replaces the path.
#[derive(Debug)]
pub struct Waveform {
    file: File,
    hash: AssetHash,
    info: AudioInfo,
    path: PathBuf,
}

impl Waveform {
    pub fn hash(&self) -> AssetHash {
        self.hash
    }

    pub fn info(&self) -> AudioInfo {
        self.info
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn point_count(&self, zoom: Zoom) -> u64 {
        self.info.frames.div_ceil(zoom.frames())
    }

    /// Read one min/max pair per channel at the selected zoom and point.
    /// O(channels) time and one seek. `peaks` must have exactly one slot per channel.
    pub fn read_point(&mut self, zoom: Zoom, point: u64, peaks: &mut [Peak]) -> Result<(), Error> {
        let channels = self.info.spec.channels;
        if peaks.len() != channels || point >= self.point_count(zoom) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid waveform point or channel buffer",
            )
            .into());
        }
        let index = record_index(self.info.frames, zoom, point);
        let offset = HEADER_BYTES as u64 + index * (channels * PEAK_BYTES) as u64;
        self.file.seek(SeekFrom::Start(offset))?;
        let mut bytes = [0; MAX_CHANNELS * PEAK_BYTES];
        self.file.read_exact(&mut bytes[..channels * PEAK_BYTES])?;
        let (pairs, _) = bytes.as_chunks::<PEAK_BYTES>();
        for (pair, peak) in pairs.iter().zip(peaks) {
            let min = f32::from_le_bytes([pair[0], pair[1], pair[2], pair[3]]);
            let max = f32::from_le_bytes([pair[4], pair[5], pair[6], pair[7]]);
            if !min.is_finite() || !max.is_finite() || min > max {
                return Err(Error::InvalidCache("invalid peak pair"));
            }
            *peak = Peak { min, max };
        }
        Ok(())
    }
}

/// Open a cache by the asset's SHA-256 or build it atomically in `cache_dir`.
/// Cache hits take O(encoded bytes) for hashing. Misses add one streaming
/// decode and O(frames × channels) peak work with fixed-size peak accumulators.
pub fn open_waveform(
    source: impl AsRef<Path>,
    cache_dir: impl AsRef<Path>,
) -> Result<Waveform, Error> {
    let cache_dir = cache_dir.as_ref();
    let mut source = File::open(source)?;
    let original = source.metadata()?;
    let hash = hash_reader(&mut source)?;
    ensure_unchanged(&source, &original)?;

    let path = cache_dir.join(format!("{hash}.xynwave"));
    match File::open(&path) {
        Ok(mut file) => match read_header(&mut file, hash) {
            Ok(info) => {
                return Ok(Waveform {
                    file,
                    hash,
                    info,
                    path,
                });
            }
            Err(Error::InvalidCache(_)) => {}
            Err(error) => return Err(error),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    fs::create_dir_all(cache_dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(cache_dir)?;
    source.rewind()?;
    let mut builder = PeakBuilder::new(BufWriter::new(temp.as_file_mut()))?;
    let info = audio::decode(source.try_clone()?, |spec, samples| {
        builder.push(spec.channels, samples)
    })?;
    builder.finish(info, hash)?;
    ensure_unchanged(&source, &original)?;
    temp.as_file().sync_all()?;

    let file = temp.persist(&path).map_err(|err| err.error)?;
    File::open(cache_dir)?.sync_all()?;
    Ok(Waveform {
        file,
        hash,
        info,
        path,
    })
}

fn ensure_unchanged(file: &File, before: &Metadata) -> Result<(), Error> {
    let after = file.metadata()?;
    if before.len() != after.len()
        || before.mtime() != after.mtime()
        || before.mtime_nsec() != after.mtime_nsec()
        || before.ctime() != after.ctime()
        || before.ctime_nsec() != after.ctime_nsec()
    {
        return Err(Error::SourceChanged);
    }
    Ok(())
}

// Points are written in order of the frame completing each window. Ties
// break from finest to coarsest. Any final partial windows follow all
// complete points, also from finest to coarsest.
fn record_index(frames: u64, zoom: Zoom, point: u64) -> u64 {
    let width = zoom.frames();
    let preceding_zooms = &Zoom::ALL[..zoom as usize];
    if point < frames / width {
        let end = (point + 1) * width;
        let prior: u64 = Zoom::ALL.iter().map(|zoom| (end - 1) / zoom.frames()).sum();
        let ties = preceding_zooms
            .iter()
            .filter(|zoom| end.is_multiple_of(zoom.frames()))
            .count();
        prior + ties as u64
    } else {
        let complete: u64 = Zoom::ALL.iter().map(|zoom| frames / zoom.frames()).sum();
        let partial = preceding_zooms
            .iter()
            .filter(|zoom| !frames.is_multiple_of(zoom.frames()))
            .count();
        complete + partial as u64
    }
}

struct PeakBuilder<W> {
    output: W,
    frames: u64,
    peaks: [[Peak; MAX_CHANNELS]; Zoom::ALL.len()],
}

impl<W: Write + Seek> PeakBuilder<W> {
    fn new(mut output: W) -> io::Result<Self> {
        output.write_all(&[0; HEADER_BYTES])?;
        Ok(Self {
            output,
            frames: 0,
            peaks: [[Peak::EMPTY; MAX_CHANNELS]; Zoom::ALL.len()],
        })
    }

    fn push(&mut self, channels: usize, samples: &[f32]) -> io::Result<()> {
        for frame in samples.chunks_exact(channels) {
            self.frames += 1;
            for zoom in Zoom::ALL {
                let peaks = &mut self.peaks[zoom as usize][..channels];
                for (peak, &value) in peaks.iter_mut().zip(frame) {
                    peak.include(value);
                }
                if self.frames.is_multiple_of(zoom.frames()) {
                    write_point(&mut self.output, peaks)?;
                }
            }
        }
        Ok(())
    }

    fn finish(mut self, info: AudioInfo, hash: AssetHash) -> io::Result<()> {
        for zoom in Zoom::ALL {
            if !self.frames.is_multiple_of(zoom.frames()) {
                write_point(
                    &mut self.output,
                    &mut self.peaks[zoom as usize][..info.spec.channels],
                )?;
            }
        }
        self.output.seek(SeekFrom::Start(0))?;
        self.output.write_all(&encode_header(info, hash))?;
        self.output.flush()
    }
}

fn write_point(output: &mut impl Write, peaks: &mut [Peak]) -> io::Result<()> {
    for peak in peaks {
        output.write_all(&peak.min.to_le_bytes())?;
        output.write_all(&peak.max.to_le_bytes())?;
        *peak = Peak::EMPTY;
    }
    Ok(())
}

fn encode_header(info: AudioInfo, hash: AssetHash) -> [u8; HEADER_BYTES] {
    let mut header = [0; HEADER_BYTES];
    header[..4].copy_from_slice(MAGIC);
    header[4..8].copy_from_slice(&VERSION.to_le_bytes());
    header[8..40].copy_from_slice(&hash.0);
    header[40] = info.spec.format as u8;
    header[41] = info.spec.channels as u8;
    header[42..44].copy_from_slice(&(info.spec.bit_depth.unwrap_or(0) as u16).to_le_bytes());
    header[44..48].copy_from_slice(&info.spec.sample_rate.to_le_bytes());
    header[48..56].copy_from_slice(&info.frames.to_le_bytes());
    header
}

fn read_header(file: &mut File, hash: AssetHash) -> Result<AudioInfo, Error> {
    let mut header = [0; HEADER_BYTES];
    file.read_exact(&mut header).map_err(|err| {
        if err.kind() == io::ErrorKind::UnexpectedEof {
            Error::InvalidCache("short header")
        } else {
            Error::Io(err)
        }
    })?;
    if &header[..4] != MAGIC || header[4..8] != VERSION.to_le_bytes() || header[8..40] != hash.0 {
        return Err(Error::InvalidCache("magic, version or hash mismatch"));
    }
    let format =
        AudioFormat::from_tag(header[40]).ok_or(Error::InvalidCache("unknown audio format"))?;
    let channels = usize::from(header[41]);
    let bits = u32::from(u16::from_le_bytes([header[42], header[43]]));
    let sample_rate = u32::from_le_bytes(header[44..48].try_into().expect("four header bytes"));
    let frames = u64::from_le_bytes(header[48..56].try_into().expect("eight header bytes"));
    if !(1..=MAX_CHANNELS).contains(&channels) || bits > 64 || sample_rate == 0 || frames == 0 {
        return Err(Error::InvalidCache("invalid audio properties"));
    }
    let points: u64 = Zoom::ALL
        .iter()
        .map(|zoom| frames.div_ceil(zoom.frames()))
        .sum();
    let expected_bytes = points
        .checked_mul((channels * PEAK_BYTES) as u64)
        .and_then(|bytes| bytes.checked_add(HEADER_BYTES as u64));
    if expected_bytes != Some(file.metadata()?.len()) {
        return Err(Error::InvalidCache("unexpected length"));
    }
    Ok(AudioInfo {
        spec: AudioSpec {
            format,
            channels,
            sample_rate,
            bit_depth: (bits != 0).then_some(bits),
        },
        frames,
    })
}
