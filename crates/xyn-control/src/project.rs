mod timeline;

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};
use std::fmt;
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, de};
use xyn_model::GainDb;
use xyn_protocol::{
    Command, Error, ErrorCode, FxAdd, FxSetParam, InputPort, OutputPort, PluginInstance,
    RouteConnect, TrackClone, TrackCreate, TrackSet,
};

pub(crate) const MAX_LABEL_CHARS: usize = 128;

const MAX_TRACKS: usize = 128;
const MAX_EFFECTS_PER_TRACK: usize = 32;
const MAX_ROUTES: usize = 512;
pub(crate) const MAX_PARAMETERS_PER_EFFECT: usize = 128;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Project {
    #[serde(deserialize_with = "unique_map")]
    tracks: BTreeMap<String, Track>,
    #[serde(deserialize_with = "unique_map")]
    patterns: BTreeMap<String, timeline::Pattern>,
    #[serde(deserialize_with = "unique_map")]
    clips: BTreeMap<String, timeline::Clip>,
    #[serde(deserialize_with = "unique_map")]
    routes: BTreeMap<String, RouteConnect>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ProjectV1 {
    #[serde(deserialize_with = "unique_map")]
    tracks: BTreeMap<String, Track>,
    #[serde(deserialize_with = "unique_map")]
    routes: BTreeMap<String, RouteConnect>,
}

impl From<ProjectV1> for Project {
    fn from(old: ProjectV1) -> Self {
        Self {
            tracks: old.tracks,
            routes: old.routes,
            ..Self::default()
        }
    }
}

/// Decode a checkpoint map in O(n log n) map operations, rejecting repeated keys.
fn unique_map<'de, D, V>(deserializer: D) -> Result<BTreeMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct UniqueMap<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> de::Visitor<'de> for UniqueMap<V> {
        type Value = BTreeMap<String, V>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a map with unique keys")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, mut input: M) -> Result<Self::Value, M::Error> {
            let mut output = BTreeMap::new();
            while let Some(key) = input.next_key::<String>()? {
                match output.entry(key) {
                    Entry::Vacant(slot) => {
                        slot.insert(input.next_value()?);
                    }
                    Entry::Occupied(slot) => {
                        return Err(de::Error::custom(format!("duplicate key {:?}", slot.key())));
                    }
                }
            }
            Ok(output)
        }
    }

    deserializer.deserialize_map(UniqueMap(PhantomData))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Track {
    name: String,
    armed: bool,
    gain_db: f32,
    #[serde(deserialize_with = "unique_map")]
    effects: BTreeMap<String, Effect>,
    effect_chain: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Effect {
    plugin_id: String,
    bypass: bool,
    #[serde(deserialize_with = "unique_map")]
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

pub(crate) fn validate_label(label: &str) -> Result<(), Error> {
    if label.trim().is_empty()
        || label.chars().count() > MAX_LABEL_CHARS
        || label.chars().any(char::is_control)
    {
        return Err(invalid(
            "expected a nonempty label of at most 128 characters without control characters",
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
    /// O(tracks) in the worst case, on the control thread.
    pub(crate) fn has_armed_track(&self) -> bool {
        self.tracks.values().any(|track| track.armed)
    }

    /// Stage a validated mutation on the control thread. Effect chain edits take
    /// O(effects) time, plus O(routes) to check removal or O(tracks log effects)
    /// to check instance uniqueness on insertion. Route cycle detection takes
    /// O((tracks + routes) log tracks) time and O(tracks + routes) temporary space.
    pub(crate) fn apply(&mut self, command: &Command) -> Result<(), Error> {
        match command {
            Command::ProjectGet(_)
            | Command::ProjectSave(_)
            | Command::ProjectOpen(_)
            | Command::ProjectUndo(_)
            | Command::ProjectRedo(_)
            | Command::ProjectTransaction(_)
            | Command::FxParameters(_)
            | Command::TransportPlay(_)
            | Command::TransportStop(_)
            | Command::TransportRecord(_)
            | Command::TransportSeek(_)
            | Command::TransportSetTempo(_) => {}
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
            Command::TrackClone(args) => self.clone_track(args)?,
            Command::TrackRemove(args) => {
                self.track_mut(&args.track_id)?;
                if self.routes.values().any(|route| destination_track(&route.destination) == args.track_id
                    || matches!(&route.source, OutputPort::Track { track_id, .. } if track_id == &args.track_id))
                {
                    return Err(invalid("disconnect incoming and outgoing routes before removing the track"));
                }
                self.tracks.remove(&args.track_id);
                self.clips.retain(|_, clip| clip.track_id != args.track_id);
            }
            Command::TrackSet(args) => {
                if let Some(gesture) = &args.gesture_id {
                    validate_label(gesture)?;
                    if args.arm.is_some() {
                        return Err(invalid("gain gestures cannot change arm state"));
                    }
                }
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
            Command::FxSetParamValue(_) => {
                return Err(error(
                    ErrorCode::Unsupported,
                    "display parameter values must be normalized before applying",
                ));
            }
            Command::FxSetParam(args) => {
                validate_label(&args.parameter_id)?;
                if let Some(gesture) = &args.gesture_id {
                    validate_label(gesture)?;
                }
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
            Command::PatternCreate(args) => self.create_pattern(args)?,
            Command::PatternSetSteps(args) => self.set_pattern_steps(args)?,
            Command::PatternSetNotes(args) => self.set_pattern_notes(args)?,
            Command::ClipPlace(args) => self.place_clip(args)?,
            Command::RouteDisconnect(args) => {
                if self.routes.remove(&args.route_id).is_none() {
                    return Err(error(ErrorCode::NotFound, "route not found"));
                }
            }
        }
        Ok(())
    }

    /// O(effects + routes) to select source data, plus the cost of adding each
    /// copied effect and validating each outgoing route on the staged project.
    fn clone_track(&mut self, args: &TrackClone) -> Result<(), Error> {
        let source = self
            .tracks
            .get(&args.source_track_id)
            .ok_or_else(|| error(ErrorCode::NotFound, "source track not found"))?;
        let exclusions: BTreeSet<_> = args.except_instance_ids.iter().collect();
        if exclusions.len() != args.except_instance_ids.len()
            || exclusions
                .iter()
                .any(|id| !source.effects.contains_key(*id))
        {
            return Err(invalid("exclusions must identify distinct source effects"));
        }
        let retained = source
            .effect_chain
            .iter()
            .filter(|id| !exclusions.contains(id));
        if args.instance_ids.len() != source.effects.len() - exclusions.len() {
            return Err(invalid("supply one new instance ID per retained effect"));
        }
        let mut effects = Vec::new();
        for id in retained {
            let new_id = args
                .instance_ids
                .get(id)
                .ok_or_else(|| invalid("retained effect has no new instance ID"))?;
            validate_id(new_id)?;
            effects.push((new_id.clone(), source.effects[id].clone()));
        }

        let mut outgoing = Vec::new();
        for route in self.routes.values() {
            if let OutputPort::Track { track_id, channel } = &route.source
                && track_id == &args.source_track_id
            {
                let route_id = args
                    .route_ids
                    .get(&route.route_id)
                    .ok_or_else(|| invalid("outgoing route has no new route ID"))?;
                outgoing.push(RouteConnect {
                    route_id: route_id.clone(),
                    source: OutputPort::Track {
                        track_id: args.new_track_id.clone(),
                        channel: *channel,
                    },
                    destination: route.destination.clone(),
                });
            }
        }
        if outgoing.len() != args.route_ids.len() {
            return Err(invalid("supply new route IDs only for outgoing routes"));
        }

        let gain = source.gain_db;
        let name = args.name.as_ref().unwrap_or(&source.name).clone();
        self.apply(&Command::TrackCreate(TrackCreate {
            track_id: args.new_track_id.clone(),
            name,
        }))?;
        for (id, effect) in effects {
            self.apply(&Command::FxAdd(xyn_protocol::FxAdd {
                track_id: args.new_track_id.clone(),
                instance_id: id.clone(),
                plugin_id: effect.plugin_id.clone(),
                slot: None,
            }))?;
            *self.track_mut(&args.new_track_id)?.effect_mut(&id)? = effect;
        }
        self.track_mut(&args.new_track_id)?.gain_db = gain;
        for route in outgoing {
            self.apply(&Command::RouteConnect(route))?;
        }
        Ok(())
    }

    /// Validate a checkpoint through the live edit rules, in O(model size + the
    /// sum of edit validation costs). Routes are checked after tracks and effects.
    pub(crate) fn validate_checkpoint(self) -> Result<Self, Error> {
        let mut checked = Self::default();
        for (track_id, track) in self.tracks {
            checked.apply(&Command::TrackCreate(TrackCreate {
                track_id: track_id.clone(),
                name: track.name,
            }))?;
            checked.apply(&Command::TrackSet(TrackSet {
                track_id: track_id.clone(),
                arm: Some(track.armed),
                gain_db: Some(track.gain_db),
                gesture_id: None,
            }))?;
            let mut effects = track.effects;
            for instance_id in track.effect_chain {
                let effect = effects.remove(&instance_id).ok_or_else(|| {
                    invalid("effect chain contains a duplicate or unknown instance")
                })?;
                checked.apply(&Command::FxAdd(FxAdd {
                    track_id: track_id.clone(),
                    instance_id: instance_id.clone(),
                    plugin_id: effect.plugin_id,
                    slot: None,
                }))?;
                for (parameter_id, value) in effect.parameters {
                    checked.apply(&Command::FxSetParam(FxSetParam {
                        track_id: track_id.clone(),
                        instance_id: instance_id.clone(),
                        parameter_id,
                        value,
                        gesture_id: None,
                    }))?;
                }
                checked
                    .track_mut(&track_id)?
                    .effect_mut(&instance_id)?
                    .bypass = effect.bypass;
            }
            if !effects.is_empty() {
                return Err(invalid("effect is missing from the checkpoint chain"));
            }
        }
        for (key, route) in self.routes {
            if key != route.route_id {
                return Err(invalid("route key does not match its ID"));
            }
            checked.apply(&Command::RouteConnect(route))?;
        }
        checked.restore_timeline(self.patterns, self.clips)?;
        Ok(checked)
    }

    pub(crate) fn require_instance(&self, instance: &PluginInstance) -> Result<(), Error> {
        self.plugin_id(&instance.track_id, &instance.instance_id)
            .map(|_| ())
    }

    /// Resolve the owning track and instance in O(log tracks + log effects).
    pub(crate) fn plugin_id(&self, track_id: &str, instance_id: &str) -> Result<&str, Error> {
        self.tracks
            .get(track_id)
            .and_then(|track| track.effects.get(instance_id))
            .map(|effect| effect.plugin_id.as_str())
            .ok_or_else(|| error(ErrorCode::NotFound, "plugin instance not found on track"))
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
