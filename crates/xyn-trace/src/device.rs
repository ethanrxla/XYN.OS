//! Device hotplug decisions derived from the registry and its stable Trace graph.

use std::collections::{BTreeMap, BTreeSet};

use crate::{Graph, LinkKey, NodeKey, events::Registry, numeric, text};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HardwareId {
    Serial(String),
    BusPath(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceKey {
    pub hardware: HardwareId,
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub profile: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Idle,
    Playing,
    Recording,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisruptiveChange {
    SampleRate(u32),
    BufferFrames(u32),
    ReconfigureRoutes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Recording,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    HoldOutput {
        device: DeviceKey,
        streams: BTreeSet<NodeKey>,
        outputs: BTreeSet<LinkKey>,
    },
    Restore {
        device: DeviceKey,
        routes: BTreeSet<LinkKey>,
    },
    ConsentRequired {
        device: DeviceKey,
        previous: DeviceKey,
        routes: BTreeSet<LinkKey>,
    },
    Deferred {
        device: DeviceKey,
        change: DisruptiveChange,
        reason: Reason,
    },
    Configure {
        device: DeviceKey,
        change: DisruptiveChange,
    },
}

#[derive(Debug, Clone, Default)]
struct Routes {
    streams: BTreeSet<NodeKey>,
    all: BTreeSet<LinkKey>,
    feeding: BTreeSet<LinkKey>,
}

#[derive(Debug, Clone)]
struct Device {
    name: Option<String>,
    routes: Routes,
}

#[derive(Debug, Default)]
pub struct DevicePolicy {
    present: BTreeMap<DeviceKey, Device>,
    saved: BTreeMap<DeviceKey, Device>,
    auto_restore: BTreeSet<DeviceKey>,
    deferred_restore: BTreeSet<DeviceKey>,
}

impl DevicePolicy {
    /// O(log configured devices). The default requires consent.
    pub fn set_auto_restore(&mut self, key: DeviceKey, enabled: bool) {
        if enabled {
            self.auto_restore.insert(key);
        } else {
            self.auto_restore.remove(&key);
        }
    }

    /// Decide a disruptive change without touching the device. O(1).
    pub fn configure(
        device: DeviceKey,
        change: DisruptiveChange,
        transport: Transport,
    ) -> Decision {
        if transport == Transport::Recording {
            Decision::Deferred {
                device,
                change,
                reason: Reason::Recording,
            }
        } else {
            Decision::Configure { device, change }
        }
    }

    /// Call after a registry event. O((objects + routes + remembered routes) log total)
    /// using ordered identity and route sets. Consecutive observations are idempotent.
    pub fn observe(
        &mut self,
        registry: &Registry,
        graph: &Graph,
        transport: Transport,
    ) -> Vec<Decision> {
        let mut by_id = BTreeMap::new();
        let mut current = BTreeMap::new();
        for (id, raw) in registry.objects() {
            if raw["type"] != "PipeWire:Interface:Device" {
                continue;
            }
            let props = &raw["info"]["props"];
            let read = |name: &str| text(&props[name]).map(str::to_owned);
            let serial =
                read("device.serial").filter(|serial| serial != "0" && serial != "unknown");
            let bus = read("device.bus-path").or_else(|| read("device.bus_path"));
            let Some(hardware) = serial
                .map(HardwareId::Serial)
                .or_else(|| bus.map(HardwareId::BusPath))
            else {
                continue;
            };
            let key = DeviceKey {
                hardware,
                vendor: read("device.vendor.id"),
                product: read("device.product.id"),
                profile: read("device.profile.name").or_else(|| read("card.profile.device")),
            };
            by_id.insert(id, key.clone());
            current.insert(
                key,
                Device {
                    name: read("device.name"),
                    routes: Routes::default(),
                },
            );
        }
        let node_devices: BTreeMap<_, _> = registry
            .objects()
            .filter_map(|(id, raw)| {
                let node = registry.node_key(id)?;
                let device = numeric(&raw["info"]["props"]["device.id"])?;
                Some((node, by_id.get(&device)?))
            })
            .collect();
        for link in graph.links().keys() {
            for node in [&link.output.node, &link.input.node] {
                if let Some(key) = node_devices.get(node) {
                    let routes = &mut current.get_mut(*key).expect("observed device").routes;
                    routes.all.insert(link.clone());
                    routes
                        .streams
                        .extend([link.output.node.clone(), link.input.node.clone()]);
                    if node == &link.input.node {
                        routes.feeding.insert(link.clone());
                    }
                }
            }
        }

        let mut decisions = Vec::new();
        for (key, device) in &self.present {
            if current.contains_key(key) {
                continue;
            }
            self.deferred_restore.remove(key);
            let saved = self
                .saved
                .entry(key.clone())
                .or_insert_with(|| device.clone());
            saved.routes.all.extend(device.routes.all.iter().cloned());
            saved
                .routes
                .streams
                .extend(device.routes.streams.iter().cloned());
            saved
                .routes
                .feeding
                .extend(device.routes.feeding.iter().cloned());
            decisions.push(Decision::HoldOutput {
                device: key.clone(),
                streams: saved.routes.streams.clone(),
                outputs: saved.routes.feeding.clone(),
            });
            if transport == Transport::Recording {
                decisions.push(Self::configure(
                    key.clone(),
                    DisruptiveChange::ReconfigureRoutes,
                    transport,
                ));
            }
        }
        for (key, device) in &current {
            let arrived = !self.present.contains_key(key);
            if !arrived
                && !(self.deferred_restore.contains(key) && transport != Transport::Recording)
            {
                continue;
            }
            self.deferred_restore.remove(key);
            if let Some(saved) = self.saved.get(key) {
                let routes: BTreeSet<_> = saved
                    .routes
                    .all
                    .difference(&device.routes.all)
                    .cloned()
                    .collect();
                if routes.is_empty() {
                    continue;
                }
                if self.auto_restore.contains(key) {
                    if transport == Transport::Recording {
                        self.deferred_restore.insert(key.clone());
                        decisions.push(Self::configure(
                            key.clone(),
                            DisruptiveChange::ReconfigureRoutes,
                            transport,
                        ));
                    } else {
                        decisions.push(Decision::Restore {
                            device: key.clone(),
                            routes,
                        });
                    }
                } else {
                    decisions.push(Decision::ConsentRequired {
                        device: key.clone(),
                        previous: key.clone(),
                        routes,
                    });
                }
            } else {
                for (previous, saved) in &self.saved {
                    if device.name.is_some()
                        && device.name == saved.name
                        && !saved.routes.all.is_empty()
                    {
                        decisions.push(Decision::ConsentRequired {
                            device: key.clone(),
                            previous: previous.clone(),
                            routes: saved.routes.all.clone(),
                        });
                    }
                }
            }
        }
        // Still-missing routes remain remembered across a flap. Once the adapter
        // reports a restored route, a later unplug captures the then-current routes.
        self.saved.retain(|key, saved| {
            !current
                .get(key)
                .is_some_and(|device| saved.routes.all.is_subset(&device.routes.all))
        });
        self.present = current;
        decisions
    }
}
