use xyn_protocol::{Error, ErrorCode, InstrumentSet, MAX_SAMPLER_ENVELOPE_MS, MAX_SAMPLER_ZONES};

use super::{Project, TrackKind, error, invalid};

impl Project {
    pub(super) fn set_instrument(&mut self, args: &InstrumentSet) -> Result<(), Error> {
        let track = self
            .tracks
            .get(&args.track_id)
            .ok_or_else(|| error(ErrorCode::NotFound, "instrument track not found"))?;
        if track.kind != TrackKind::Instrument {
            return Err(error(
                ErrorCode::Unsupported,
                "sampler definitions require an instrument track",
            ));
        }
        if let Some(definition) = &args.sampler {
            if definition.zones.is_empty() || definition.zones.len() > MAX_SAMPLER_ZONES {
                return Err(invalid("expected 1 through 128 sampler zones"));
            }
            for zone in &definition.zones {
                if !crate::storage::valid_hash(&zone.asset) {
                    return Err(invalid("expected a lowercase 64-digit sampler asset hash"));
                }
                let asset = self
                    .assets
                    .get(&zone.asset)
                    .ok_or_else(|| error(ErrorCode::NotFound, "sampler asset is not registered"))?;
                if zone.root_key > 127
                    || [zone.key_range, zone.velocity_range]
                        .iter()
                        .any(|[start, end]| start > end || *end > 127)
                {
                    return Err(invalid("invalid sampler note or velocity range"));
                }
                if zone
                    .trim
                    .is_some_and(|[start, end]| start >= end || end > asset.frames)
                {
                    return Err(invalid(
                        "sampler trim must be a nonempty source-frame interval",
                    ));
                }
                if let Some(envelope) = &zone.envelope
                    && (envelope
                        .sustain
                        .is_some_and(|value| !(0.0..=1.0).contains(&value))
                        || [
                            envelope.attack_ms,
                            envelope.hold_ms,
                            envelope.decay_ms,
                            envelope.release_ms,
                        ]
                        .into_iter()
                        .flatten()
                        .any(|duration| duration > MAX_SAMPLER_ENVELOPE_MS))
                {
                    return Err(invalid("invalid sampler envelope"));
                }
            }
        }
        self.track_mut(&args.track_id)?
            .sampler
            .clone_from(&args.sampler);
        Ok(())
    }
}
