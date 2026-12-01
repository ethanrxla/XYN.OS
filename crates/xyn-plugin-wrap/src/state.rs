use std::{
    fs::File,
    io::{self, Read},
    path::PathBuf,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use xyn_media::{AssetHash, decode_verified_file};
use xyn_sampler::{Channels, Envelope, Sampler, SamplerConfig, SamplerZone, TriggerMode};

const VERSION: u32 = 1;
const MAX_STATE: usize = 1024 * 1024;
const MAX_ZONES: usize = 128;
const MAX_AUDIO_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    zones: Vec<Zone>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Zone {
    asset: PathBuf,
    sha256: String,
    root_key: Option<u8>,
    keys: Option<[u8; 2]>,
    velocities: Option<[u8; 2]>,
    gain: Option<f32>,
    pan: Option<f32>,
    coarse_semitones: Option<i16>,
    fine_cents: Option<f32>,
    trim: Option<[usize; 2]>,
    #[serde(default)]
    reverse: bool,
    #[serde(default)]
    gated: bool,
    loop_points: Option<[usize; 2]>,
    choke_group: Option<u8>,
    envelope: Option<EnvelopeState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvelopeState {
    attack_ms: u64,
    hold_ms: u64,
    decay_ms: u64,
    sustain: f32,
    release_ms: u64,
}

#[derive(Debug)]
pub(crate) struct State {
    document: Document,
    zones: Vec<SamplerZone>,
}

fn bad(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

impl Default for State {
    fn default() -> Self {
        Self {
            document: Document {
                version: VERSION,
                zones: Vec::new(),
            },
            zones: Vec::new(),
        }
    }
}

impl State {
    /// Decode and validate on the control thread. O(encoded bytes + decoded
    /// samples + zones × 128). A failed load cannot replace the old state.
    pub(crate) fn load(input: impl Read, rate: u32) -> io::Result<Self> {
        let mut bytes = Vec::new();
        input.take((MAX_STATE + 1) as u64).read_to_end(&mut bytes)?;
        if bytes.len() > MAX_STATE {
            return Err(bad("sampler state exceeds 1 MiB"));
        }
        let document: Document = serde_json::from_slice(&bytes)?;
        if document.version != VERSION || document.zones.len() > MAX_ZONES {
            return Err(bad("unsupported sampler state version or zone count"));
        }

        if serde_json::to_vec(&document)?.len() > MAX_STATE {
            return Err(bad("serialized sampler state exceeds 1 MiB"));
        }
        let mut budget = MAX_AUDIO_BYTES / size_of::<f32>();
        let zones = document
            .zones
            .iter()
            .map(|zone| zone.prepare(&mut budget))
            .collect::<io::Result<_>>()?;
        let state = Self { document, zones };
        state.sampler(rate)?;
        Ok(state)
    }

    pub(crate) fn save(&self, output: impl io::Write) -> io::Result<()> {
        serde_json::to_writer(output, &self.document)?;
        Ok(())
    }

    pub(crate) fn sampler(&self, rate: u32) -> io::Result<Sampler> {
        Sampler::new(
            SamplerConfig {
                sample_rate: rate,
                ..SamplerConfig::default()
            },
            self.zones.clone(),
        )
        .map_err(|err| bad(err.to_string()))
    }
}

impl Zone {
    fn prepare(&self, budget: &mut usize) -> io::Result<SamplerZone> {
        let hash = self.sha256.as_bytes();
        if !self.asset.is_absolute() || hash.len() != 64 || !hash.iter().all(u8::is_ascii_hexdigit)
        {
            return Err(bad("asset requires an absolute path and SHA-256"));
        }
        let mut expected = [0; 32];
        for (index, byte) in expected.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&self.sha256[index * 2..index * 2 + 2], 16)
                .map_err(|_| bad("invalid SHA-256"))?;
        }

        use rustix::fs::{Mode, OFlags, open};
        let file = File::from(open(
            &self.asset,
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )?);
        let meta = file.metadata()?;
        if !meta.is_file() || meta.len() > MAX_AUDIO_BYTES as u64 {
            return Err(bad("asset must be a regular file at most 256 MiB"));
        }

        let mut pcm = Vec::new();
        let info = decode_verified_file(file, AssetHash(expected), |spec, block| {
            if !matches!(spec.channels, 1 | 2) || block.len() > *budget {
                return Err(bad("asset exceeds sampler channel or PCM limits"));
            }
            *budget -= block.len();
            pcm.try_reserve(block.len())?;
            pcm.extend_from_slice(block);
            Ok(())
        })
        .map_err(|error| bad(error.to_string()))?;

        let channels = match info.spec.channels {
            1 => Channels::Mono,
            2 => Channels::Stereo,
            _ => return Err(bad("sampler asset must be mono or stereo")),
        };
        let mut zone = SamplerZone::new(pcm.into(), channels, info.spec.sample_rate);
        zone.root_key = self.root_key.unwrap_or(zone.root_key);
        if let Some([start, end]) = self.keys {
            zone.keys = start..=end;
        }
        if let Some([start, end]) = self.velocities {
            zone.velocities = start..=end;
        }
        if let Some([start, end]) = self.trim {
            zone.trim = start..end;
        }
        zone.gain = self.gain.unwrap_or(zone.gain);
        zone.pan = self.pan.unwrap_or(zone.pan);
        zone.coarse_semitones = self.coarse_semitones.unwrap_or_default();
        zone.fine_cents = self.fine_cents.unwrap_or_default();
        zone.reverse = self.reverse;
        if self.gated {
            zone.mode = TriggerMode::Gated;
        }
        zone.loop_points = self.loop_points.map(|[start, end]| start..end);
        zone.choke_group = self.choke_group;
        if let Some(env) = &self.envelope {
            zone.envelope = Envelope {
                attack: Duration::from_millis(env.attack_ms),
                hold: Duration::from_millis(env.hold_ms),
                decay: Duration::from_millis(env.decay_ms),
                sustain: env.sustain,
                release: Duration::from_millis(env.release_ms),
            };
        }
        Ok(zone)
    }
}
