//! Read-only PipeWire graph snapshots. Numeric IDs are used only to resolve a single dump.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

pub const MAX_DUMP_BYTES: usize = 1024 * 1024;
const MAX_KEY_BYTES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeKey(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Audio,
    Midi,
    Control,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortKey {
    pub node: NodeKey,
    pub direction: Direction,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkKey {
    pub output: PortKey,
    pub input: PortKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub description: Option<String>,
    pub media_class: Option<String>,
    pub sample_rate: Option<u32>,
    pub owner: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub media: Media,
    pub channel: Option<String>,
    pub sample_rate: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub state: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Graph {
    nodes: BTreeMap<NodeKey, Node>,
    ports: BTreeMap<PortKey, Port>,
    links: BTreeMap<LinkKey, Link>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DumpError {
    TooLarge {
        limit: usize,
    },
    Json {
        line: usize,
        column: usize,
        message: String,
    },
    /// For semantic errors, this is the zero-based array position and field path.
    Object {
        index: usize,
        field: &'static str,
        reason: ObjectError,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ObjectError {
    Invalid,
    Duplicate,
    MissingReference,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkError {
    UnknownPort,
    WrongDirection,
    UnknownMedia,
    MediaMismatch,
    AlreadyLinked,
    FeedbackCycle,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Changes<K> {
    pub added: Vec<K>,
    pub removed: Vec<K>,
    pub changed: Vec<K>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GraphDiff {
    pub nodes: Changes<NodeKey>,
    pub ports: Changes<PortKey>,
    pub links: Changes<LinkKey>,
}

struct Object<'a> {
    index: usize,
    value: &'a Value,
}

impl Object<'_> {
    fn error(&self, field: &'static str, reason: ObjectError) -> DumpError {
        DumpError::Object {
            index: self.index,
            field,
            reason,
        }
    }

    fn id(&self, field: &'static str, value: &Value) -> Result<u32, DumpError> {
        numeric(value).ok_or_else(|| self.error(field, ObjectError::Invalid))
    }

    fn props(&self) -> &Value {
        &self.value["info"]["props"]
    }

    fn name(&self, candidates: &[&str], fallback: &'static str) -> Result<String, DumpError> {
        candidates
            .iter()
            .find_map(|&key| text(&self.props()[key]))
            .filter(|key| key.len() <= MAX_KEY_BYTES)
            .map(str::to_owned)
            .ok_or_else(|| self.error(fallback, ObjectError::Invalid))
    }
}

fn numeric(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .and_then(|n| n.try_into().ok())
        .or_else(|| value.as_str()?.parse().ok())
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.trim().is_empty())
}

fn media(props: &Value) -> Media {
    match text(&props["media.type"]).or_else(|| text(&props["format.dsp"])) {
        Some(value) if value.eq_ignore_ascii_case("audio") || value.contains(" audio") => {
            Media::Audio
        }
        Some(value) if value.eq_ignore_ascii_case("midi") || value.contains("midi") => Media::Midi,
        Some(value) if value.eq_ignore_ascii_case("control") || value.contains("control") => {
            Media::Control
        }
        _ => Media::Unknown,
    }
}

impl Graph {
    /// Parse one bounded dump in O(input bytes + objects log objects) time and O(input bytes)
    /// space, counting map-key comparisons separately. Unknown object types and fields are ignored.
    pub fn parse(bytes: &[u8]) -> Result<Self, DumpError> {
        if bytes.len() > MAX_DUMP_BYTES {
            return Err(DumpError::TooLarge {
                limit: MAX_DUMP_BYTES,
            });
        }
        let values: Vec<Value> = serde_json::from_slice(bytes).map_err(|e| DumpError::Json {
            line: e.line(),
            column: e.column(),
            message: e.to_string(),
        })?;
        for (index, value) in values.iter().enumerate() {
            let object = Object { index, value };
            if text(&value["type"]).is_none() {
                return Err(object.error("type", ObjectError::Invalid));
            }
        }
        let objects = |kind: &'static str| {
            values.iter().enumerate().filter_map(move |(index, value)| {
                (value["type"].as_str() == Some(kind)).then_some(Object { index, value })
            })
        };
        let mut graph = Self::default();
        let mut ids = HashSet::new();
        let mut node_ids = HashMap::new();
        let mut port_ids = HashMap::new();
        let mut check_id = |object: &Object<'_>| {
            let id = object.id("id", &object.value["id"])?;
            if !ids.insert(id) {
                return Err(object.error("id", ObjectError::Duplicate));
            }
            Ok(id)
        };
        for object in objects("PipeWire:Interface:Node") {
            let id = check_id(&object)?;
            let props = object.props();
            let key = NodeKey(object.name(&["node.name", "object.path"], "node.name")?);
            let node = Node {
                description: text(&props["node.description"]).map(str::to_owned),
                media_class: text(&props["media.class"]).map(str::to_owned),
                sample_rate: numeric(&props["audio.rate"]).filter(|&rate| rate != 0),
                owner: text(&props["application.name"])
                    .or_else(|| text(&props["node.owner"]))
                    .map(str::to_owned),
            };
            if graph.nodes.insert(key.clone(), node).is_some() {
                return Err(object.error("node.name", ObjectError::Duplicate));
            }
            node_ids.insert(id, key);
        }
        for object in objects("PipeWire:Interface:Port") {
            let id = check_id(&object)?;
            let props = object.props();
            let node_id = object.id("node.id", &props["node.id"])?;
            let node = node_ids
                .get(&node_id)
                .ok_or_else(|| object.error("node.id", ObjectError::MissingReference))?;
            let direction = match text(&object.value["info"]["direction"])
                .or_else(|| text(&props["port.direction"]))
            {
                Some("input" | "in") => Direction::Input,
                Some("output" | "out") => Direction::Output,
                _ => return Err(object.error("info.direction", ObjectError::Invalid)),
            };
            let key = PortKey {
                node: node.clone(),
                direction,
                name: object.name(&["port.alias", "object.path", "port.name"], "port.name")?,
            };
            let port = Port {
                media: media(props),
                channel: text(&props["audio.channel"]).map(str::to_owned),
                sample_rate: numeric(&props["audio.rate"])
                    .filter(|&rate| rate != 0)
                    .or(graph.nodes[node].sample_rate),
            };
            if graph.ports.insert(key.clone(), port).is_some() {
                return Err(object.error("port.name", ObjectError::Duplicate));
            }
            port_ids.insert(id, key);
        }
        for object in objects("PipeWire:Interface:Link") {
            check_id(&object)?;
            let info = &object.value["info"];
            let endpoint = |field: &'static str, prop: &str, direction| {
                let raw = if info[field].is_null() {
                    &object.props()[prop]
                } else {
                    &info[field]
                };
                let id = object.id(field, raw)?;
                let key = port_ids
                    .get(&id)
                    .ok_or_else(|| object.error(field, ObjectError::MissingReference))?;
                if key.direction != direction {
                    return Err(object.error(field, ObjectError::Invalid));
                }
                Ok(key.clone())
            };
            let output = endpoint("output-port-id", "link.output.port", Direction::Output)?;
            let input = endpoint("input-port-id", "link.input.port", Direction::Input)?;
            let link = Link {
                state: text(&info["state"]).map(str::to_owned),
            };
            if graph
                .links
                .insert(LinkKey { output, input }, link)
                .is_some()
            {
                return Err(object.error("link endpoints", ObjectError::Duplicate));
            }
        }
        Ok(graph)
    }

    pub fn nodes(&self) -> &BTreeMap<NodeKey, Node> {
        &self.nodes
    }
    pub fn ports(&self) -> &BTreeMap<PortKey, Port> {
        &self.ports
    }
    pub fn links(&self) -> &BTreeMap<LinkKey, Link> {
        &self.links
    }

    /// O((old + new) log(old + new)) map comparisons. Results are sorted by stable key.
    pub fn diff(&self, next: &Self) -> GraphDiff {
        GraphDiff {
            nodes: changes(&self.nodes, &next.nodes),
            ports: changes(&self.ports, &next.ports),
            links: changes(&self.links, &next.links),
        }
    }

    /// Validate a proposal without altering the graph. Cycle detection uses iterative
    /// node-level reachability, O(nodes + links) expected time and auxiliary space.
    pub fn validate_link(&self, link: &LinkKey) -> Result<(), LinkError> {
        let output = self.ports.get(&link.output).ok_or(LinkError::UnknownPort)?;
        let input = self.ports.get(&link.input).ok_or(LinkError::UnknownPort)?;
        if link.output.direction != Direction::Output || link.input.direction != Direction::Input {
            return Err(LinkError::WrongDirection);
        }
        if output.media == Media::Unknown || input.media == Media::Unknown {
            return Err(LinkError::UnknownMedia);
        }
        if output.media != input.media {
            return Err(LinkError::MediaMismatch);
        }
        if self.links.contains_key(link) {
            return Err(LinkError::AlreadyLinked);
        }

        let mut downstream = HashMap::<&NodeKey, Vec<&NodeKey>>::new();
        for edge in self.links.keys() {
            downstream
                .entry(&edge.output.node)
                .or_default()
                .push(&edge.input.node);
        }
        let mut visited = HashSet::new();
        let mut pending = vec![&link.input.node];
        while let Some(node) = pending.pop() {
            if node == &link.output.node {
                return Err(LinkError::FeedbackCycle);
            }
            if visited.insert(node)
                && let Some(edges) = downstream.get(node)
            {
                pending.extend(edges.iter().copied());
            }
        }
        Ok(())
    }
}

fn changes<K: Ord + Clone, V: PartialEq>(old: &BTreeMap<K, V>, new: &BTreeMap<K, V>) -> Changes<K> {
    let added = new
        .keys()
        .filter(|key| !old.contains_key(*key))
        .cloned()
        .collect();
    let removed = old
        .keys()
        .filter(|key| !new.contains_key(*key))
        .cloned()
        .collect();
    let changed = new
        .iter()
        .filter(|(key, value)| old.get(*key).is_some_and(|before| before != *value))
        .map(|(key, _)| key.clone())
        .collect();
    Changes {
        added,
        removed,
        changed,
    }
}
