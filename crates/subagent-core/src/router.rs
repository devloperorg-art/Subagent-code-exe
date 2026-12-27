use serde::{Deserialize, Serialize};
use crate::provider::ModelInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Workload {
    Architecture,
    Coding,
    Debugging,
    Testing,
    Documentation,
    Research,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingPreferences {
    pub prefer_low_cost: bool,
    pub require_tool_calling: bool,
    pub require_streaming: bool,
    pub minimum_context_window: Option<u32>,
}

impl Default for RoutingPreferences {
    fn default() -> Self {
        Self {
            prefer_low_cost: false,
            require_tool_calling: false,
            require_streaming: true,
            minimum_context_window: None,
        }
    }
}

/// Deterministic capability-based routing. It intentionally does not claim
/// that a provider/model is intrinsically better; users can override the
/// returned recommendation in the UI.
pub fn recommend_model<'a>(
    workload: Workload,
    models: &'a [ModelInfo],
    preferences: &RoutingPreferences,
) -> Option<&'a ModelInfo> {
    models.iter()
        .filter(|model| model.enabled)
        .filter(|model| !preferences.require_tool_calling || model.supports_tools)
        .filter(|model| !preferences.require_streaming || model.supports_streaming)
        .filter(|model| preferences.minimum_context_window
            .is_none_or(|minimum| model.context_window.is_some_and(|size| size >= minimum)))
        .max_by(|a, b| score(workload, a, preferences).total_cmp(&score(workload, b, preferences)))
}

fn score(workload: Workload, model: &ModelInfo, preferences: &RoutingPreferences) -> f64 {
    let workload_signal = match workload {
        Workload::Architecture | Workload::Debugging => 2.0,
        Workload::Coding | Workload::Testing => 1.5,
        Workload::Documentation | Workload::Research => 1.0,
    };
    let context = model.context_window.unwrap_or(0) as f64 / 1_000_000.0;
    let tools = if model.supports_tools { 1.0 } else { 0.0 };
    let streaming = if model.supports_streaming { 0.5 } else { 0.0 };
    let cost = if preferences.prefer_low_cost {
        let input = model.cost_input_per_million.unwrap_or(f64::MAX / 4.0);
        let output = model.cost_output_per_million.unwrap_or(f64::MAX / 4.0);
        if input.is_finite() && output.is_finite() { 1.0 / (1.0 + input + output) } else { 0.0 }
    } else {
        0.0
    };
    workload_signal + context + tools + streaming + cost
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, tools: bool) -> ModelInfo {
        ModelInfo {
            id: id.into(), provider_id: "provider".into(), display_name: id.into(),
            context_window: Some(64_000), supports_tools: tools, supports_streaming: true,
            input_modalities: vec!["text".into()], cost_input_per_million: Some(1.0),
            cost_output_per_million: Some(2.0), enabled: true,
        }
    }

    #[test]
    fn respects_required_tool_support() {
        let models = vec![model("no-tools", false), model("with-tools", true)];
        let preferences = RoutingPreferences { require_tool_calling: true, ..Default::default() };
        assert_eq!(recommend_model(Workload::Coding, &models, &preferences).unwrap().id, "with-tools");
    }
}
