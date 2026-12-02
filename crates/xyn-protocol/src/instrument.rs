use serde::{Deserialize, Serialize};

pub const MAX_SAMPLER_ZONES: usize = 128;
pub const MAX_SAMPLER_ENVELOPE_MS: u64 =
    ((u64::MAX as u128 * 1000) / crate::MAX_SAMPLE_RATE as u128) as u64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstrumentSet {
    pub track_id: String,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub sampler: Option<SamplerDefinition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SamplerDefinition {
    pub zones: Vec<SamplerZone>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SamplerZone {
    pub asset: String,
    #[serde(default = "root_key")]
    pub root_key: u8,
    #[serde(default = "midi_range")]
    pub key_range: [u8; 2],
    #[serde(default = "midi_range")]
    pub velocity_range: [u8; 2],
    #[serde(default)]
    pub mode: SamplerMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim: Option<[u64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<SamplerEnvelope>,
}

impl SamplerZone {
    pub fn new(asset: String) -> Self {
        Self {
            asset,
            root_key: root_key(),
            key_range: midi_range(),
            velocity_range: midi_range(),
            mode: SamplerMode::Gated,
            trim: None,
            envelope: None,
        }
    }
}

const fn root_key() -> u8 {
    60
}
const fn midi_range() -> [u8; 2] {
    [0, 127]
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SamplerMode {
    #[default]
    Gated,
    OneShot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SamplerEnvelope {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attack_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hold_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decay_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sustain: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_ms: Option<u64>,
}

#[test]
fn sampler_schema_requires_explicit_set_or_clear_and_bounds_zones() {
    use serde_json::json;
    let action = crate::action("instrument.set").unwrap();
    assert_eq!(action.scope, crate::Capability::Edit);
    assert_eq!(action.arguments["required"], json!(["trackId", "sampler"]));
    let sampler = &action.arguments["properties"]["sampler"]["anyOf"];
    assert_eq!(sampler[0]["type"], "null");
    let zones = &sampler[1]["properties"]["zones"];
    assert_eq!(zones["minItems"], 1);
    assert_eq!(zones["maxItems"], MAX_SAMPLER_ZONES);
    let zone = &zones["items"];
    assert_eq!(zone["additionalProperties"], false);
    assert_eq!(zone["properties"]["asset"]["pattern"], "^[a-f0-9]{64}$");
    assert_eq!(zone["properties"]["rootKey"]["maximum"], 127);
}
