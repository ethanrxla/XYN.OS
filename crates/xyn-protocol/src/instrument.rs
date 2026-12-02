//! What an instrument track sounds like: the Xyn Sampler definition saved with the project.
//!
//! Plain data keyed by registered asset hashes, never paths. The export and the live engine
//! resolve each hash through the asset store, as they do for audio clips. Field names and ranges
//! mirror `xyn_sampler::SamplerZone` and the export document's zone (`xyn-render`), so a zone
//! means the same thing in a project, an export and the Xyn Sampler plug-in's state.

use serde::{Deserialize, Serialize};

/// Zones per instrument, the Xyn Sampler plug-in's own state limit.
pub const MAX_INSTRUMENT_ZONES: usize = 128;

/// How a zone answers a note-off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ZoneMode {
    /// The note-off starts the release (and loops need this mode).
    #[default]
    Gated,
    /// The sample plays to its end whatever the note-off does.
    OneShot,
}

impl ZoneMode {
    pub fn is_default(&self) -> bool {
        *self == Self::Gated
    }
}

/// Volume envelope; an absent field keeps the sampler's default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ZoneEnvelope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decay_ms: Option<u64>,
    /// Linear level from 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustain: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_ms: Option<u64>,
}

/// One sample mapped over a key and velocity range.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstrumentZone {
    /// Registered asset hash (64 lowercase hex).
    pub asset: String,
    /// The key that plays the sample at its own pitch, 0 to 127 (default 60).
    #[serde(default = "middle_c")]
    pub root_key: u8,
    /// Inclusive, 0 to 127 (default the whole range).
    #[serde(default = "full_range")]
    pub key_range: [u8; 2],
    /// Inclusive, 0 to 127 (default 1 to 127: velocity 0 is a note-off).
    #[serde(default = "all_velocities")]
    pub velocity_range: [u8; 2],
    #[serde(default, skip_serializing_if = "ZoneMode::is_default")]
    pub mode: ZoneMode,
    /// Linear amplitude gain (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<f32>,
    /// Stereo balance from -1 (left) to 1 (right).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coarse_semitones: Option<i16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fine_cents: Option<f32>,
    /// Half-open source frame interval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<[usize; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reverse: bool,
    /// Half-open source frame interval; gated zones only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_points: Option<[usize; 2]>,
    /// Zones in one group choke older notes on the same MIDI channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choke_group: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<ZoneEnvelope>,
}

fn middle_c() -> u8 {
    60
}

fn full_range() -> [u8; 2] {
    [0, 127]
}

fn all_velocities() -> [u8; 2] {
    [1, 127]
}

impl InstrumentZone {
    /// The one-zone default: the whole sample on every key and velocity, rooted at middle C,
    /// gated. The export's pattern rendering used exactly this before instruments were saved.
    pub fn whole(asset: impl Into<String>) -> Self {
        Self {
            asset: asset.into(),
            root_key: middle_c(),
            key_range: full_range(),
            velocity_range: all_velocities(),
            mode: ZoneMode::Gated,
            gain: None,
            pan: None,
            coarse_semitones: None,
            fine_cents: None,
            trim: None,
            reverse: false,
            loop_points: None,
            choke_group: None,
            envelope: None,
        }
    }

    /// Ranges and values that every consumer accepts. Asset existence and frame bounds are
    /// checked where the asset store is known.
    pub fn validate(&self) -> Result<(), &'static str> {
        let hash = self.asset.as_bytes();
        if hash.len() != 64
            || !hash
                .iter()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
        {
            return Err("zone asset must be a 64-character lowercase SHA-256");
        }
        let range = |[low, high]: [u8; 2]| low <= high && high <= 127;
        if self.root_key > 127 || !range(self.key_range) || !range(self.velocity_range) {
            return Err("zone keys and velocities must be ordered ranges in 0–127");
        }
        if self
            .gain
            .is_some_and(|gain| !gain.is_finite() || gain < 0.0)
        {
            return Err("zone gain must be a finite non-negative linear gain");
        }
        if self.pan.is_some_and(|pan| !(-1.0..=1.0).contains(&pan)) {
            return Err("zone pan must be from -1 to 1");
        }
        if self
            .coarse_semitones
            .is_some_and(|semi| !(-48..=48).contains(&semi))
        {
            return Err("zone coarse tuning must be from -48 to 48 semitones");
        }
        if self
            .fine_cents
            .is_some_and(|cents| !(-100.0..=100.0).contains(&cents))
        {
            return Err("zone fine tuning must be from -100 to 100 cents");
        }
        if self.trim.is_some_and(|[start, end]| start >= end) {
            return Err("zone trim must be a non-empty frame interval");
        }
        if let Some([start, end]) = self.loop_points {
            if start >= end {
                return Err("zone loop must be a non-empty frame interval");
            }
            if self.mode != ZoneMode::Gated {
                return Err("zone loops require gated mode");
            }
        }
        if let Some(envelope) = self.envelope
            && envelope
                .sustain
                .is_some_and(|level| !(0.0..=1.0).contains(&level))
        {
            return Err("zone envelope sustain must be from 0 to 1");
        }
        Ok(())
    }
}

/// An instrument track's sampler: its zones, in priority order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SamplerDefinition {
    pub zones: Vec<InstrumentZone>,
}

impl SamplerDefinition {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.zones.is_empty() || self.zones.len() > MAX_INSTRUMENT_ZONES {
            return Err("a sampler needs 1–128 zones");
        }
        self.zones.iter().try_for_each(InstrumentZone::validate)
    }

    /// Every registered asset the definition plays, in zone order (may repeat).
    pub fn assets(&self) -> impl Iterator<Item = &str> {
        self.zones.iter().map(|zone| zone.asset.as_str())
    }
}

/// `instrument.set`: replace an instrument track's whole sampler definition, or clear it with
/// `sampler: null`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstrumentSet {
    pub track_id: String,
    pub sampler: Option<SamplerDefinition>,
}

/// `instrument.setSample`: the one-zone default over one registered asset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstrumentSetSample {
    pub track_id: String,
    pub asset: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn a_bare_zone_takes_the_defaults_and_round_trips() {
        let zone: InstrumentZone =
            serde_json::from_value(serde_json::json!({"asset":HASH})).unwrap();
        assert_eq!(zone, InstrumentZone::whole(HASH));
        let back = serde_json::to_value(&zone).unwrap();
        assert_eq!(
            back,
            serde_json::json!({"asset":HASH,"rootKey":60,"keyRange":[0,127],"velocityRange":[1,127]})
        );
    }

    #[test]
    fn bad_zones_are_refused() {
        let base = InstrumentZone::whole(HASH);
        let cases: Vec<Box<dyn Fn(&mut InstrumentZone)>> = vec![
            Box::new(|zone| zone.asset = "ABC".into()),
            Box::new(|zone| zone.asset = HASH.to_uppercase()),
            Box::new(|zone| zone.root_key = 128),
            Box::new(|zone| zone.key_range = [70, 60]),
            Box::new(|zone| zone.velocity_range = [0, 128]),
            Box::new(|zone| zone.pan = Some(1.5)),
            Box::new(|zone| zone.gain = Some(f32::NAN)),
            Box::new(|zone| zone.trim = Some([10, 10])),
            Box::new(|zone| {
                zone.mode = ZoneMode::OneShot;
                zone.loop_points = Some([0, 10]);
            }),
        ];
        for (index, case) in cases.iter().enumerate() {
            let mut zone = base.clone();
            case(&mut zone);
            assert!(zone.validate().is_err(), "case {index}");
        }
        assert!(SamplerDefinition { zones: vec![] }.validate().is_err());
        assert!(
            serde_json::from_value::<InstrumentZone>(serde_json::json!({"asset":HASH,"extra":1}))
                .is_err()
        );
    }
}
