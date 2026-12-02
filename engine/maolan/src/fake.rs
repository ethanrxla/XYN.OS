//! In-memory engine for unit tests: it keeps what a Maolan engine would hold, logs every call,
//! and can refuse or time out on a chosen call.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use crate::backend::{
    Backend, BackendError, BackendResult, ClipKind, ClipLoad, DeviceInfo, MASTER_OUTPUT,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FakeTrack {
    pub(crate) level: f32,
    pub(crate) muted: bool,
    pub(crate) armed: bool,
    pub(crate) clips: Vec<ClipLoad>,
    /// An instrument track (MIDI in, no audio in).
    pub(crate) instrument_track: bool,
    /// The loaded instrument's state, on an instrument track.
    pub(crate) instrument: Option<Vec<u8>>,
}

#[derive(Debug)]
pub(crate) struct Fake {
    pub(crate) tracks: BTreeMap<String, FakeTrack>,
    pub(crate) master: FakeTrack,
    pub(crate) routed: BTreeSet<String>,
    pub(crate) playing: bool,
    pub(crate) position: u64,
    pub(crate) tempo: f64,
    pub(crate) loop_range: Option<(u64, u64)>,
    pub(crate) restarts: usize,
    pub(crate) calls: Vec<String>,
    /// Fail the first call whose log line starts with the prefix, without effect.
    pub(crate) fail: Vec<(String, BackendError)>,
    pub(crate) rate: u32,
}

impl Default for Fake {
    fn default() -> Self {
        Self {
            tracks: BTreeMap::new(),
            master: FakeTrack::default(),
            routed: BTreeSet::new(),
            playing: false,
            position: 0,
            tempo: 120.0,
            loop_range: None,
            restarts: 0,
            calls: Vec::new(),
            fail: Vec::new(),
            rate: 48_000,
        }
    }
}

impl Fake {
    pub(crate) fn fail_on(&mut self, prefix: &str, err: BackendError) {
        self.fail.push((prefix.into(), err));
    }

    fn call(&mut self, line: String) -> BackendResult<()> {
        if let Some(at) = self
            .fail
            .iter()
            .position(|(prefix, _)| line.starts_with(prefix))
        {
            let (_, err) = self.fail.remove(at);
            self.calls.push(format!("{line} -> {err}"));
            return Err(err);
        }
        self.calls.push(line);
        Ok(())
    }

    fn track(&mut self, name: &str) -> BackendResult<&mut FakeTrack> {
        if name == MASTER_OUTPUT {
            return Ok(&mut self.master);
        }
        self.tracks
            .get_mut(name)
            .ok_or_else(|| BackendError::Rejected(format!("no track {name}")))
    }

    /// Calls since the last take, for checking exactly what an edit sent.
    pub(crate) fn take_calls(&mut self) -> Vec<String> {
        std::mem::take(&mut self.calls)
    }
}

/// Tests keep a handle to the fake while the session owns the adapter.
pub(crate) type Shared = Rc<RefCell<Fake>>;

impl Backend for Shared {
    fn identity(&self) -> String {
        self.borrow().identity()
    }
    fn device(&self) -> DeviceInfo {
        self.borrow().device()
    }
    fn add_track(&mut self, name: &str) -> BackendResult<()> {
        self.borrow_mut().add_track(name)
    }
    fn remove_track(&mut self, name: &str) -> BackendResult<()> {
        self.borrow_mut().remove_track(name)
    }
    fn route_to_output(&mut self, name: &str) -> BackendResult<()> {
        self.borrow_mut().route_to_output(name)
    }
    fn set_level(&mut self, name: &str, db: f32) -> BackendResult<()> {
        self.borrow_mut().set_level(name, db)
    }
    fn toggle_mute(&mut self, name: &str) -> BackendResult<()> {
        self.borrow_mut().toggle_mute(name)
    }
    fn toggle_arm(&mut self, name: &str) -> BackendResult<()> {
        self.borrow_mut().toggle_arm(name)
    }
    fn add_clip(&mut self, track: &str, clip: &ClipLoad) -> BackendResult<()> {
        self.borrow_mut().add_clip(track, clip)
    }
    fn add_instrument_track(&mut self, name: &str) -> BackendResult<()> {
        self.borrow_mut().add_instrument_track(name)
    }
    fn load_instrument(&mut self, track: &str, state: &[u8]) -> BackendResult<()> {
        self.borrow_mut().load_instrument(track, state)
    }
    fn unload_instrument(&mut self, track: &str) -> BackendResult<()> {
        self.borrow_mut().unload_instrument(track)
    }
    fn set_loop(&mut self, range: Option<(u64, u64)>) -> BackendResult<()> {
        self.borrow_mut().set_loop(range)
    }
    fn remove_clip(&mut self, track: &str, kind: ClipKind, index: usize) -> BackendResult<()> {
        self.borrow_mut().remove_clip(track, kind, index)
    }
    fn play(&mut self) -> BackendResult<()> {
        self.borrow_mut().play()
    }
    fn stop(&mut self) -> BackendResult<u64> {
        self.borrow_mut().stop()
    }
    fn seek(&mut self, sample: u64) -> BackendResult<()> {
        self.borrow_mut().seek(sample)
    }
    fn set_tempo(&mut self, bpm: f64) -> BackendResult<()> {
        self.borrow_mut().set_tempo(bpm)
    }
    fn track_names(&mut self) -> BackendResult<Vec<String>> {
        self.borrow_mut().track_names()
    }
    fn restart(&mut self) -> BackendResult<()> {
        self.borrow_mut().restart()
    }
}

impl Backend for Fake {
    fn identity(&self) -> String {
        "fake".into()
    }

    fn device(&self) -> DeviceInfo {
        DeviceInfo {
            sample_rate_hz: self.rate,
            period_frames: 1024,
            input_channels: 2,
            output_channels: 2,
        }
    }

    fn add_track(&mut self, name: &str) -> BackendResult<()> {
        self.call(format!("add_track {name}"))?;
        if self.tracks.contains_key(name) {
            return Err(BackendError::Rejected("duplicate".into()));
        }
        self.tracks.insert(name.into(), FakeTrack::default());
        Ok(())
    }

    fn remove_track(&mut self, name: &str) -> BackendResult<()> {
        self.call(format!("remove_track {name}"))?;
        self.tracks.remove(name);
        self.routed.remove(name);
        Ok(())
    }

    fn route_to_output(&mut self, name: &str) -> BackendResult<()> {
        self.call(format!("route {name}"))?;
        self.track(name)?;
        self.routed.insert(name.into());
        Ok(())
    }

    fn set_level(&mut self, name: &str, db: f32) -> BackendResult<()> {
        self.call(format!("level {name} {db}"))?;
        self.track(name)?.level = db;
        Ok(())
    }

    fn toggle_mute(&mut self, name: &str) -> BackendResult<()> {
        self.call(format!("mute {name}"))?;
        let track = self.track(name)?;
        track.muted = !track.muted;
        Ok(())
    }

    fn toggle_arm(&mut self, name: &str) -> BackendResult<()> {
        self.call(format!("arm {name}"))?;
        let track = self.track(name)?;
        track.armed = !track.armed;
        Ok(())
    }

    fn add_clip(&mut self, track: &str, clip: &ClipLoad) -> BackendResult<()> {
        self.call(format!("add_clip {track} {}", clip.clip_id))?;
        if (clip.kind == ClipKind::Midi) != self.track(track)?.instrument_track {
            return Err(BackendError::Rejected(
                "clip kind does not fit the track".into(),
            ));
        }
        self.track(track)?.clips.push(clip.clone());
        Ok(())
    }

    fn remove_clip(&mut self, track: &str, kind: ClipKind, index: usize) -> BackendResult<()> {
        let line = match kind {
            ClipKind::Audio => format!("remove_clip {track} {index}"),
            ClipKind::Midi => format!("remove_midi_clip {track} {index}"),
        };
        self.call(line)?;
        let clips = &mut self.track(track)?.clips;
        if let Some(at) = clips
            .iter()
            .enumerate()
            .filter(|(_, clip)| clip.kind == kind)
            .nth(index)
            .map(|(at, _)| at)
        {
            clips.remove(at);
        }
        Ok(())
    }

    fn add_instrument_track(&mut self, name: &str) -> BackendResult<()> {
        self.call(format!("add_instrument_track {name}"))?;
        if self.tracks.contains_key(name) {
            return Err(BackendError::Rejected("duplicate".into()));
        }
        self.tracks.insert(
            name.into(),
            FakeTrack {
                instrument_track: true,
                ..FakeTrack::default()
            },
        );
        Ok(())
    }

    fn load_instrument(&mut self, track: &str, state: &[u8]) -> BackendResult<()> {
        self.call(format!("load_instrument {track}"))?;
        if self.playing {
            return Err(BackendError::Rejected(
                "stop playback before loading CLAP plugins".into(),
            ));
        }
        let held = self.track(track)?;
        if !held.instrument_track || held.instrument.is_some() {
            return Err(BackendError::Rejected(
                "not an empty instrument track".into(),
            ));
        }
        held.instrument = Some(state.to_vec());
        Ok(())
    }

    fn unload_instrument(&mut self, track: &str) -> BackendResult<()> {
        self.call(format!("unload_instrument {track}"))?;
        self.track(track)?.instrument = None;
        Ok(())
    }

    fn set_loop(&mut self, range: Option<(u64, u64)>) -> BackendResult<()> {
        self.call(match range {
            Some((start, end)) => format!("loop {start}..{end}"),
            None => "loop off".into(),
        })?;
        self.loop_range = range;
        Ok(())
    }

    fn play(&mut self) -> BackendResult<()> {
        self.call("play".into())?;
        self.playing = true;
        Ok(())
    }

    fn stop(&mut self) -> BackendResult<u64> {
        self.call("stop".into())?;
        self.playing = false;
        Ok(self.position)
    }

    fn seek(&mut self, sample: u64) -> BackendResult<()> {
        self.call(format!("seek {sample}"))?;
        self.position = sample;
        Ok(())
    }

    fn set_tempo(&mut self, bpm: f64) -> BackendResult<()> {
        self.call(format!("tempo {bpm}"))?;
        self.tempo = bpm;
        Ok(())
    }

    fn track_names(&mut self) -> BackendResult<Vec<String>> {
        Ok(self.tracks.keys().cloned().collect())
    }

    fn restart(&mut self) -> BackendResult<()> {
        self.call("restart".into())?;
        self.tracks.clear();
        self.routed.clear();
        self.master = FakeTrack::default();
        self.playing = false;
        self.position = 0;
        self.tempo = 120.0;
        self.loop_range = None;
        self.restarts += 1;
        Ok(())
    }
}
