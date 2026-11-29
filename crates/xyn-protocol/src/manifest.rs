use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const PLUGIN_MANIFEST_SCHEMA_VERSION: u32 = 1;

/// Declarative metadata for a registered plugin descriptor and its parameter IDs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginManifest {
    pub schema_version: u32,
    pub plugin_id: String,
    pub display_name: String,
    pub role: PluginRole,
    pub compatible_plugin_versions: Vec<String>,
    pub instance_scope: PluginInstanceScope,
    pub mcp_parameter_control: bool,
    pub inputs: Vec<PluginInput>,
    pub parameters: BTreeMap<String, ParameterSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginRole {
    Compressor,
    Eq,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginInstanceScope {
    Track,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginInput {
    pub bus: u16,
    pub name: String,
    pub kind: PluginInputKind,
    pub channels: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginInputKind {
    Main,
    Auxiliary,
    Sidechain,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParameterSpec {
    pub display_name: String,
    pub unit: ParameterUnit,
    pub min: f64,
    pub max: f64,
    #[serde(rename = "type")]
    pub value_type: ParameterType,
    pub conversion: ParameterConversion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParameterUnit {
    #[serde(rename = "dB")]
    Decibels,
    #[serde(rename = "Hz")]
    Hertz,
    #[serde(rename = "ms")]
    Milliseconds,
    #[serde(rename = "percent")]
    Percent,
    #[serde(rename = "ratio")]
    Ratio,
    #[serde(rename = "semitones")]
    Semitones,
    #[serde(rename = "unitless")]
    Unitless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParameterType {
    Continuous,
    Integer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParameterConversion {
    Linear,
    Logarithmic,
}
