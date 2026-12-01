use xyn_protocol::{BusKind, Error, ErrorCode, InputMonitor, TrackSet};

use super::{Project, Track, TrackKind, error, invalid};

pub(super) const DEFAULT_ROW_HEIGHT: u16 = 36;

pub(super) fn default_row_height() -> u16 {
    DEFAULT_ROW_HEIGHT
}
pub(super) fn default_height(height: &u16) -> bool {
    *height == DEFAULT_ROW_HEIGHT
}
pub(super) fn unity_mix() -> f32 {
    1.0
}
pub(super) fn is_unity_mix(mix: &f32) -> bool {
    *mix == unity_mix()
}
pub(super) fn is_zero(value: &f32) -> bool {
    *value == 0.0
}
pub(super) fn automatic_order(order: &i32) -> bool {
    *order == 0
}

pub(super) fn check_mix(mix: f32) -> Result<f32, Error> {
    if !(0.0..=1.0).contains(&mix) {
        return Err(invalid("insert mix must be between 0 and 1"));
    }
    Ok(mix)
}

impl Project {
    /// O((tracks + graph edges) log tracks) when setting a main output.
    pub(super) fn set_main_output(&mut self, id: &str, output: &str) -> Result<(), Error> {
        self.validate_source(id)?;
        let target = if output == "master" {
            self.master_track_id()
        } else {
            let bus = self
                .tracks
                .get(output)
                .ok_or_else(|| error(ErrorCode::NotFound, "main output bus not found"))?;
            if bus.kind != TrackKind::Bus {
                return Err(invalid("main output must be a bus ID or master"));
            }
            output
        };
        self.reject_cycle(id, target, None)?;
        self.track_mut(id)?.main_output = Some(output.to_owned());
        Ok(())
    }

    pub(super) fn main_target<'a>(&'a self, track: &'a Track, master: &'a str) -> Option<&'a str> {
        track
            .main_output
            .as_deref()
            .map(|target| if target == "master" { master } else { target })
    }
}

impl Track {
    /// O(colour bytes). All values are validated before the staged model
    /// becomes visible to the engine or the session.
    pub(super) fn apply_mixer_fields(&mut self, args: &TrackSet) -> Result<(), Error> {
        if let Some(solo) = args.solo {
            if solo && self.kind == TrackKind::Master {
                return Err(invalid("the master cannot be soloed"));
            }
            self.solo = solo;
        }
        if let Some(solo_safe) = args.solo_safe {
            if self.kind != TrackKind::Bus {
                return Err(invalid("soloSafe applies to buses and returns"));
            }
            self.solo_safe = solo_safe;
        }
        if let Some(pan) = args.pan {
            if !(-1.0..=1.0).contains(&pan) {
                return Err(invalid("pan must be between -1 and 1"));
            }
            self.pan = Some(pan);
        }
        if let Some(monitor) = args.input_monitor {
            if monitor != InputMonitor::Off
                && !matches!(self.kind, TrackKind::Audio | TrackKind::Instrument)
            {
                return Err(invalid(
                    "inputMonitor requires an audio or instrument track",
                ));
            }
            self.input_monitor = monitor;
        }
        if let Some(colour) = &args.colour {
            if let Some(hex) = colour
                && (hex.len() != 7
                    || !hex.starts_with('#')
                    || !hex.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit))
            {
                return Err(invalid("colour must be a #RRGGBB value or null"));
            }
            self.colour.clone_from(colour);
        }
        if let Some(order) = args.display_order {
            self.display_order = order;
        }
        if let Some(height) = args.row_height {
            if !(20..=512).contains(&height) {
                return Err(invalid("rowHeight must be between 20 and 512"));
            }
            self.row_height = height;
        }
        if let Some(folded) = args.folded {
            if folded && self.kind != TrackKind::Bus {
                return Err(invalid("folded requires a bus or return"));
            }
            self.folded = folded;
        }
        if let Some(kind) = args.bus_kind {
            if self.kind != TrackKind::Bus {
                return Err(invalid("busKind applies to buses and returns"));
            }
            self.bus_kind = kind;
        }
        if let Some(invert) = args.phase_invert {
            self.phase_invert = invert;
        }
        if let Some(swap) = args.swap_lr {
            self.swap_lr = swap;
        }
        if let Some(separation) = args.stereo_separation {
            if !(-1.0..=1.0).contains(&separation) {
                return Err(invalid("stereoSeparation must be between -1 and 1"));
            }
            self.stereo_separation = separation;
        }
        if let Some(off) = args.fx_off {
            self.fx_off = off;
        }
        if let Some(tap) = args.meter_tap {
            self.meter_tap = tap;
        }
        Ok(())
    }

    pub(super) fn mixer_edit(&self, id: String) -> TrackSet {
        TrackSet {
            track_id: id,
            arm: Some(self.armed),
            muted: Some(self.muted),
            gain_db: Some(self.gain_db),
            solo: Some(self.solo),
            solo_safe: (self.kind == TrackKind::Bus || self.solo_safe).then_some(self.solo_safe),
            pan: self.pan,
            input_monitor: Some(self.input_monitor),
            colour: Some(self.colour.clone()),
            display_order: Some(self.display_order),
            row_height: Some(self.row_height),
            folded: Some(self.folded),
            bus_kind: (self.kind == TrackKind::Bus || self.bus_kind != BusKind::Bus)
                .then_some(self.bus_kind),
            phase_invert: Some(self.phase_invert),
            swap_lr: Some(self.swap_lr),
            stereo_separation: Some(self.stereo_separation),
            fx_off: Some(self.fx_off),
            meter_tap: Some(self.meter_tap),
            ..TrackSet::default()
        }
    }
}
