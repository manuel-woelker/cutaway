use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::id_string::IdString;

/// Stable identifier for a metric in a Cutaway inventory.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct MetricId(IdString);

impl MetricId {
    /// Returns the metric ID as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Generates a fresh KSUID-backed metric ID.
    pub fn generate() -> Self {
        Self(IdString::generate())
    }
}

impl From<&'static str> for MetricId {
    fn from(value: &'static str) -> Self {
        Self(IdString::from(value))
    }
}

impl From<Arc<String>> for MetricId {
    fn from(value: Arc<String>) -> Self {
        Self(IdString::from(value))
    }
}

impl From<String> for MetricId {
    fn from(value: String) -> Self {
        Self(IdString::from(value))
    }
}

impl From<IdString> for MetricId {
    fn from(value: IdString) -> Self {
        Self(value)
    }
}

impl From<ksuid::Ksuid> for MetricId {
    fn from(value: ksuid::Ksuid) -> Self {
        Self(IdString::from(value))
    }
}

impl<'de> Deserialize<'de> for MetricId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::from)
    }
}

impl fmt::Display for MetricId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq<&str> for MetricId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<MetricId> for &str {
    fn eq(&self, other: &MetricId) -> bool {
        *self == other.as_str()
    }
}

#[cfg(test)]
mod tests {
    use crate::MetricId;

    #[test]
    fn serializes_as_json_string() {
        let id = MetricId::from("http.requests");

        assert_eq!(serde_json::to_string(&id).unwrap(), r#""http.requests""#);
    }

    #[test]
    fn deserializes_from_json_string() {
        let id: MetricId = serde_json::from_str(r#""http.requests""#).unwrap();

        assert_eq!(id, "http.requests");
    }

    #[test]
    fn generates_ksuid_backed_metric_ids() {
        let first = MetricId::generate();
        let second = MetricId::generate();

        assert_eq!(first.as_str().len(), 27);
        assert_ne!(first, second);
    }
}
