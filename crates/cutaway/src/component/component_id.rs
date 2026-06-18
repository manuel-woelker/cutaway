use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::id_string::IdString;

/// Stable identifier for a component in a Cutaway inventory.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ComponentId(IdString);

impl ComponentId {
    /// Returns the component ID as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Generates a fresh KSUID-backed component ID.
    pub fn generate() -> Self {
        Self(IdString::generate())
    }
}

impl From<&'static str> for ComponentId {
    fn from(value: &'static str) -> Self {
        Self(IdString::from(value))
    }
}

impl From<Arc<String>> for ComponentId {
    fn from(value: Arc<String>) -> Self {
        Self(IdString::from(value))
    }
}

impl From<String> for ComponentId {
    fn from(value: String) -> Self {
        Self(IdString::from(value))
    }
}

impl From<IdString> for ComponentId {
    fn from(value: IdString) -> Self {
        Self(value)
    }
}

impl From<ksuid::Ksuid> for ComponentId {
    fn from(value: ksuid::Ksuid) -> Self {
        Self(IdString::from(value))
    }
}

impl<'de> Deserialize<'de> for ComponentId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::from)
    }
}

impl fmt::Display for ComponentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq<&str> for ComponentId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<ComponentId> for &str {
    fn eq(&self, other: &ComponentId) -> bool {
        *self == other.as_str()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::{ComponentId, IdString};

    #[test]
    fn accepts_static_strings() {
        let id = ComponentId::from("api-gateway");

        assert_eq!(id.as_str(), "api-gateway");
    }

    #[test]
    fn accepts_shared_owned_strings() {
        let source = Arc::new("component-catalog".to_string());
        let id = ComponentId::from(Arc::clone(&source));

        assert_eq!(id.as_str(), "component-catalog");
    }

    #[test]
    fn accepts_existing_id_strings() {
        let id = ComponentId::from(IdString::from("api-gateway"));

        assert_eq!(id, "api-gateway");
    }

    #[test]
    fn serializes_as_a_json_string() {
        let id = ComponentId::from("api-gateway");

        assert_eq!(serde_json::to_string(&id).unwrap(), r#""api-gateway""#);
    }

    #[test]
    fn deserializes_from_a_json_string() {
        let id: ComponentId = serde_json::from_str(r#""api-gateway""#).unwrap();

        assert_eq!(id, "api-gateway");
    }

    #[test]
    fn accepts_ksuids() {
        let ksuid = ksuid::Ksuid::new(0, [1; 16]);
        let id = ComponentId::from(ksuid);

        assert_eq!(id.as_str(), ksuid.to_base62());
    }

    #[test]
    fn generates_ksuid_backed_component_ids() {
        let first = ComponentId::generate();
        let second = ComponentId::generate();

        assert_eq!(first.as_str().len(), 27);
        assert_ne!(first, second);
    }
}
