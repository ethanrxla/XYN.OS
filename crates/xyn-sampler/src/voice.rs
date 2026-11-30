use crate::{Interpolation, zone::PreparedZone};

#[derive(Debug, Default)]
pub(crate) struct Slot {
    pub(crate) voice: Option<Voice>,
    last: [f64; 2],
    tail: [f64; 2],
    tail_frames: u64,
}

impl Slot {
    pub(crate) fn stop(&mut self, declick: u64) {
        if self.voice.take().is_some() {
            // Preserve the last audible contribution, including any existing
            // tail. A repeated steal can never accumulate extra tails.
            self.tail = self.last;
            self.tail_frames = declick;
        }
    }

    pub(crate) fn rank(&self) -> (u8, u64, u64) {
        match self.voice.as_ref() {
            None => (0, 0, 0),
            Some(voice) => match &voice.gate {
                Gate::Released(release) => (1, release.at, voice.note),
                _ => (2, voice.note, 0),
            },
        }
    }

    pub(crate) fn next(
        &mut self,
        zones: &[PreparedZone],
        declick: u64,
        interpolation: Interpolation,
    ) -> [f64; 2] {
        let mut output = [0.0; 2];
        if let Some(voice) = &mut self.voice {
            let (frame, done) = voice.next(&zones[voice.zone], declick, interpolation);
            output = frame;
            if done {
                self.voice = None;
            }
        }
        if self.tail_frames != 0 {
            let tail_gain = self.tail_frames as f64 / declick as f64;
            for (out, tail) in output.iter_mut().zip(self.tail) {
                *out += tail * tail_gain;
            }
            self.tail_frames -= 1;
        }
        self.last = output;
        output
    }
}

#[derive(Debug)]
pub(crate) struct Voice {
    pub(crate) zone: usize,
    pub(crate) channel: u8,
    pub(crate) key: u8,
    pub(crate) note: u64,
    pub(crate) gate: Gate,
    age: u64,
    velocity: f64,
    phase: f64,
    wrapped: bool,
}

#[derive(Debug)]
pub(crate) enum Gate {
    Held,
    Sustained,
    Released(Release),
}

#[derive(Debug)]
pub(crate) struct Release {
    at: u64,
    elapsed: u64,
    frames: u64,
    level: f64,
    start_fade: f64,
}

impl Voice {
    pub(crate) fn new(zone: usize, channel: u8, key: u8, note: u64, velocity: u8) -> Self {
        Self {
            zone,
            channel,
            key,
            note,
            gate: Gate::Held,
            age: 0,
            velocity: (f64::from(velocity) / 127.0).powi(2),
            phase: 0.0,
            wrapped: false,
        }
    }

    pub(crate) fn release(&mut self, zone: &PreparedZone, declick: u64, clock: u64) {
        self.gate = Gate::Released(Release {
            at: clock,
            elapsed: 0,
            frames: zone.envelope.release.max(declick),
            level: zone.envelope.level(self.age),
            start_fade: self.age.min(declick) as f64 / declick as f64,
        });
    }

    fn next(
        &mut self,
        zone: &PreparedZone,
        declick: u64,
        interpolation: Interpolation,
    ) -> ([f64; 2], bool) {
        let active_loop = zone.loop_range.as_ref();
        let step = zone.steps[usize::from(self.key)];
        let fade_out = if active_loop.is_some() {
            1.0
        } else {
            let remaining = (zone.frames as f64 - self.phase) / step;
            (remaining / declick as f64).clamp(0.0, 1.0)
        };
        let (level, fade_in, released) = match &mut self.gate {
            Gate::Released(release) => {
                let remaining = (release.frames - release.elapsed) as f64 / release.frames as f64;
                release.elapsed += 1;
                (
                    release.level * remaining,
                    release.start_fade,
                    release.elapsed == release.frames,
                )
            }
            _ => (
                zone.envelope.level(self.age),
                self.age.saturating_add(1).min(declick) as f64 / declick as f64,
                false,
            ),
        };
        let samples = zone.interpolate(self.phase, active_loop, self.wrapped, interpolation);
        let gain = self.velocity * level * fade_in.min(fade_out);
        let output = [
            samples[0] * gain * zone.gains[0],
            samples[1] * gain * zone.gains[1],
        ];

        self.age = self.age.saturating_add(1);
        self.phase += step;
        if let Some(points) = active_loop
            && self.phase >= points.end as f64
        {
            let offset =
                (self.phase - points.start as f64).rem_euclid((points.end - points.start) as f64);
            self.phase = points.start as f64 + offset;
            self.wrapped = true;
        }
        (output, released || self.phase >= zone.frames as f64)
    }
}
