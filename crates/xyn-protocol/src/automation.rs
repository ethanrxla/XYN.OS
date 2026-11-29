use serde::{Deserialize, Serialize};

pub const MAX_AUTOMATION_POINTS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum AutomationTarget {
    TrackGain {
        track_id: String,
    },
    PluginParameter {
        track_id: String,
        instance_id: String,
        parameter_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutomationCurve {
    Step,
    Linear,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AutomationValue {
    Normalized(f32),
    Display(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationPoint {
    pub tick: u32,
    pub value: AutomationValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NormalizedPoint {
    pub tick: u32,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationSetPoints {
    pub target: AutomationTarget,
    pub curve: AutomationCurve,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationClear {
    pub target: AutomationTarget,
}

impl AutomationCurve {
    /// O(log points) and O(1) space. Points are the lane's ordered normalized data.
    /// Hold the endpoint outside the range; return None for an empty lane.
    pub fn evaluate(self, points: &[NormalizedPoint], tick: u32) -> Option<f32> {
        let after = points.partition_point(|point| point.tick <= tick);
        if after == 0 {
            return points.first().map(|point| point.value);
        }
        let left = points[after - 1];
        let Some(right) = points.get(after).filter(|_| self == Self::Linear) else {
            return Some(left.value);
        };
        let width = right.tick.saturating_sub(left.tick);
        if width == 0 {
            return Some(left.value);
        }
        let fraction = f64::from(tick.saturating_sub(left.tick)) / f64::from(width);
        Some((f64::from(left.value) + fraction * f64::from(right.value - left.value)) as f32)
    }

    /// O(blocks log points) and O(1) space, without allocation, locks or syscalls.
    /// The engine supplies each block's tick. Return false without writing if the
    /// slices have different lengths or the lane is empty.
    pub fn render(
        self,
        points: &[NormalizedPoint],
        block_ticks: &[u32],
        output: &mut [f32],
    ) -> bool {
        if points.is_empty() || block_ticks.len() != output.len() {
            return false;
        }
        for (&tick, output) in block_ticks.iter().zip(output) {
            if let Some(value) = self.evaluate(points, tick) {
                *output = value;
            }
        }
        true
    }
}
