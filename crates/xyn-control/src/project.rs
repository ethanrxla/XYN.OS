use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use xyn_model::GainDb;
use xyn_protocol::{
    Command, Error, ErrorCode, FxAdd, FxBypass, FxSetParam, InputPort, OutputPort, PluginInstance,
    RouteConnect, TrackCreate, TrackSet,
};

const MAX_TRACKS: usize = 128;
const MAX_EFFECTS_PER_TRACK: usize = 32;
const MAX_ROUTES: usize = 512;
const MAX_PARAMETERS_PER_EFFECT: usize = 128;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Project {
    tracks: BTreeMap<String, Track>,
    routes: BTreeMap<String, RouteConnect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Track {
    name: String,
    armed: bool,
    gain_db: f32,
    effects: BTreeMap<String, Effect>,
    effect_chain: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Effect {
    plugin_id: String,
    bypass: bool,
    parameters: BTreeMap<String, f32>,
}

pub(crate) fn error(code: ErrorCode, message: impl Into<String>) -> Error {
    Error {
        code,
        message: message.into(),
    }
}

fn invalid(message: &str) -> Error {
    error(ErrorCode::InvalidArgument, message)
}

fn validate_label(label: &str) -> Result<(), Error> {
    if label.trim().is_empty() || label.len() > 128 || label.chars().any(char::is_control) {
        return Err(invalid(
            "expected a nonempty label of at most 128 bytes without control characters",
        ));
    }
    Ok(())
}

fn validate_id(id: &str) -> Result<(), Error> {
    if id.len() != 36
        || !id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
            }
        })
    {
        return Err(invalid("expected a canonical lowercase UUID"));
    }
    Ok(())
}

fn require_space(count: usize, limit: usize) -> Result<(), Error> {
    if count >= limit {
        return Err(error(ErrorCode::ResourceLimit, "project capacity reached"));
    }
    Ok(())
}

impl Project {
    /// Stage a validated mutation on the control thread. Effect chain edits take
    /// O(effects) time, plus O(routes) to check removal or O(tracks log effects)
    /// to check instance uniqueness on insertion. Route cycle detection takes
    /// O((tracks + routes) log tracks) time and O(tracks + routes) temporary space.
    pub(crate) fn apply(&mut self, command: &Command) -> Result<(), Error> {
        match command {
            Command::ProjectGet(_)
            | Command::ProjectSave(_)
            | Command::ProjectOpen(_)
            | Command::EventsSince(_)
            | Command::FxParameters(_) => {}
            Command::TrackCreate(args) => {
                validate_id(&args.track_id)?;
                validate_label(&args.name)?;
                if self.tracks.contains_key(&args.track_id) {
                    return Err(invalid("track ID already exists"));
                }
                require_space(self.tracks.len(), MAX_TRACKS)?;
                self.tracks.insert(
                    args.track_id.clone(),
                    Track {
                        name: args.name.clone(),
                        armed: false,
                        gain_db: GainDb::UNITY.db(),
                        effects: BTreeMap::new(),
                        effect_chain: Vec::new(),
                    },
                );
            }
            Command::TrackRemove(args) => {
                self.track_mut(&args.track_id)?;
                let is_routed = self.routes.values().any(|route| {
                    destination_track(&route.destination) == args.track_id
                        || matches!(&route.source, OutputPort::Track { track_id, .. } if track_id == &args.track_id)
                });
                if is_routed {
                    return Err(invalid("disconnect the track routes before removing it"));
                }
                self.tracks.remove(&args.track_id);
            }
            Command::TrackSet(args) => {
                let track = self.track_mut(&args.track_id)?;
                if args.arm.is_none() && args.gain_db.is_none() {
                    return Err(invalid("supply arm or gainDb"));
                }
                if let Some(gain) = args.gain_db {
                    track.gain_db = GainDb::new(gain)
                        .map_err(|err| invalid(&err.to_string()))?
                        .db();
                }
                if let Some(armed) = args.arm {
                    track.armed = armed;
                }
            }
            Command::FxAdd(args) => {
                validate_id(&args.instance_id)?;
                validate_label(&args.plugin_id)?;
                if self
                    .tracks
                    .values()
                    .any(|track| track.effects.contains_key(&args.instance_id))
                {
                    return Err(invalid("plugin instance ID already exists"));
                }
                let track = self.track_mut(&args.track_id)?;
                require_space(track.effects.len(), MAX_EFFECTS_PER_TRACK)?;
                let slot = args.slot.map_or(track.effect_chain.len(), usize::from);
                if slot > track.effect_chain.len() {
                    return Err(invalid("effect insertion slot is out of range"));
                }
                track.effect_chain.insert(slot, args.instance_id.clone());
                track.effects.insert(
                    args.instance_id.clone(),
                    Effect {
                        plugin_id: args.plugin_id.clone(),
                        bypass: false,
                        parameters: BTreeMap::new(),
                    },
                );
            }
            Command::FxMove(args) => {
                let chain = &mut self.track_mut(&args.track_id)?.effect_chain;
                let previous = chain
                    .iter()
                    .position(|id| id == &args.instance_id)
                    .ok_or_else(|| {
                        error(ErrorCode::NotFound, "plugin instance not found on track")
                    })?;
                let slot = usize::from(args.slot);
                if slot >= chain.len() {
                    return Err(invalid("effect destination slot is out of range"));
                }
                let instance = chain.remove(previous);
                chain.insert(slot, instance);
            }
            Command::FxBypass(args) => {
                self.track_mut(&args.track_id)?
                    .effect_mut(&args.instance_id)?
                    .bypass = args.bypass;
            }
            Command::FxRemove(args) => {
                self.require_instance(args)?;
                if self.routes.values().any(|route| match &route.destination {
                    InputPort::Plugin { instance_id, .. }
                    | InputPort::Sidechain { instance_id, .. } => instance_id == &args.instance_id,
                    InputPort::Track { .. } => false,
                }) {
                    return Err(invalid(
                        "disconnect the plugin input routes before removing the instance",
                    ));
                }
                let track = self.track_mut(&args.track_id)?;
                track.effects.remove(&args.instance_id);
                track.effect_chain.retain(|id| id != &args.instance_id);
            }
            Command::FxSetParam(args) => {
                validate_label(&args.parameter_id)?;
                if !(0.0..=1.0).contains(&args.value) {
                    return Err(invalid("parameter value must be in 0–1"));
                }
                let effect = self
                    .track_mut(&args.track_id)?
                    .effect_mut(&args.instance_id)?;
                if !effect.parameters.contains_key(&args.parameter_id) {
                    require_space(effect.parameters.len(), MAX_PARAMETERS_PER_EFFECT)?;
                }
                effect
                    .parameters
                    .insert(args.parameter_id.clone(), args.value);
            }
            Command::RouteConnect(route) => {
                self.validate_route(route)?;
                self.routes.insert(route.route_id.clone(), route.clone());
            }
            Command::RouteDisconnect(args) => {
                if self.routes.remove(&args.route_id).is_none() {
                    return Err(error(ErrorCode::NotFound, "route not found"));
                }
            }
        }
        Ok(())
    }

    /// Rebuild a checkpoint through the same validators as live edits and retain
    /// the ordered commands for a single atomic engine restore.
    pub(crate) fn restore(self) -> Result<(Self, Vec<Command>), Error> {
        let mut staged = Self::default();
        let mut commands = Vec::new();
        let mut stage = |command| {
            staged.apply(&command)?;
            commands.push(command);
            Ok(())
        };
        for (track_id, track) in self.tracks {
            stage(Command::TrackCreate(TrackCreate {
                track_id: track_id.clone(),
                name: track.name,
            }))?;
            stage(Command::TrackSet(TrackSet {
                track_id: track_id.clone(),
                arm: Some(track.armed),
                gain_db: Some(track.gain_db),
            }))?;
            let mut effects = track.effects;
            for instance_id in track.effect_chain {
                let effect = effects
                    .remove(&instance_id)
                    .ok_or_else(|| invalid("invalid checkpoint effect chain"))?;
                stage(Command::FxAdd(FxAdd {
                    track_id: track_id.clone(),
                    instance_id: instance_id.clone(),
                    plugin_id: effect.plugin_id,
                    slot: None,
                }))?;
                if effect.bypass {
                    stage(Command::FxBypass(FxBypass {
                        track_id: track_id.clone(),
                        instance_id: instance_id.clone(),
                        bypass: true,
                    }))?;
                }
                for (parameter_id, value) in effect.parameters {
                    stage(Command::FxSetParam(FxSetParam {
                        track_id: track_id.clone(),
                        instance_id: instance_id.clone(),
                        parameter_id,
                        value,
                    }))?;
                }
            }
            if !effects.is_empty() {
                return Err(invalid("checkpoint effect missing from chain"));
            }
        }
        for (id, route) in self.routes {
            if id != route.route_id {
                return Err(invalid("checkpoint route ID does not match its key"));
            }
            stage(Command::RouteConnect(route))?;
        }
        Ok((staged, commands))
    }

    pub(crate) fn require_instance(&self, instance: &PluginInstance) -> Result<(), Error> {
        if self
            .tracks
            .get(&instance.track_id)
            .is_some_and(|track| track.effects.contains_key(&instance.instance_id))
        {
            Ok(())
        } else {
            Err(error(
                ErrorCode::NotFound,
                "plugin instance not found on track",
            ))
        }
    }

    fn track_mut(&mut self, id: &str) -> Result<&mut Track, Error> {
        self.tracks
            .get_mut(id)
            .ok_or_else(|| error(ErrorCode::NotFound, "track not found"))
    }

    fn validate_route(&self, route: &RouteConnect) -> Result<(), Error> {
        validate_id(&route.route_id)?;
        require_space(self.routes.len(), MAX_ROUTES)?;
        if self.routes.contains_key(&route.route_id)
            || self.routes.values().any(|existing| {
                existing.source == route.source && existing.destination == route.destination
            })
        {
            return Err(invalid("route already exists"));
        }
        let destination = destination_track(&route.destination);
        let track = self
            .tracks
            .get(destination)
            .ok_or_else(|| error(ErrorCode::NotFound, "destination track not found"))?;
        if let InputPort::Plugin { instance_id, .. } | InputPort::Sidechain { instance_id, .. } =
            &route.destination
            && !track.effects.contains_key(instance_id)
        {
            return Err(error(
                ErrorCode::NotFound,
                "destination plugin instance not found on track",
            ));
        }
        match &route.source {
            OutputPort::Device { device_id, .. } => validate_label(device_id),
            OutputPort::Track { track_id, .. } => {
                if !self.tracks.contains_key(track_id) {
                    return Err(error(ErrorCode::NotFound, "source track not found"));
                }
                if self.reaches(destination, track_id) {
                    return Err(invalid("route would introduce a track cycle"));
                }
                Ok(())
            }
        }
    }

    fn reaches(&self, from: &str, target: &str) -> bool {
        let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for route in self.routes.values() {
            if let OutputPort::Track { track_id, .. } = &route.source {
                edges
                    .entry(track_id)
                    .or_default()
                    .push(destination_track(&route.destination));
            }
        }
        let mut pending = vec![from];
        let mut visited = BTreeSet::new();
        while let Some(track) = pending.pop() {
            if track == target {
                return true;
            }
            if visited.insert(track)
                && let Some(next) = edges.get(track)
            {
                pending.extend(next);
            }
        }
        false
    }
}

impl Track {
    fn effect_mut(&mut self, id: &str) -> Result<&mut Effect, Error> {
        self.effects
            .get_mut(id)
            .ok_or_else(|| error(ErrorCode::NotFound, "plugin instance not found on track"))
    }
}

fn destination_track(port: &InputPort) -> &str {
    match port {
        InputPort::Track { track_id, .. }
        | InputPort::Plugin { track_id, .. }
        | InputPort::Sidechain { track_id, .. } => track_id,
    }
}
