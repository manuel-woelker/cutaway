use serde::Serialize;

/// Optional layout guidance for component graph renderers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentLayoutHints {
    /// Preferred hierarchy level for the component.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
}
