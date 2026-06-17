use std::fmt;
use std::sync::Arc;

use serde::Serialize;

/// Identifier string optimized for stable component and dependency IDs.
#[derive(Clone, Debug)]
pub enum IdString {
    /// A compile-time string literal.
    Static(&'static str),

    /// A shared owned string for IDs created at runtime.
    Shared(Arc<String>),
}

impl IdString {
    /// Returns the identifier as a string slice.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Static(value) => value,
            Self::Shared(value) => value.as_str(),
        }
    }

    /// Generates a fresh KSUID-backed identifier.
    pub fn generate() -> Self {
        ksuid::Ksuid::generate().into()
    }
}

impl From<&'static str> for IdString {
    fn from(value: &'static str) -> Self {
        Self::Static(value)
    }
}

impl From<Arc<String>> for IdString {
    fn from(value: Arc<String>) -> Self {
        Self::Shared(value)
    }
}

impl From<String> for IdString {
    fn from(value: String) -> Self {
        Self::Shared(Arc::new(value))
    }
}

impl From<ksuid::Ksuid> for IdString {
    fn from(value: ksuid::Ksuid) -> Self {
        value.to_base62().into()
    }
}

impl fmt::Display for IdString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq for IdString {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for IdString {}

impl PartialEq<&str> for IdString {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<IdString> for &str {
    fn eq(&self, other: &IdString) -> bool {
        *self == other.as_str()
    }
}

impl Serialize for IdString {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::IdString;

    #[test]
    fn accepts_static_strings() {
        let id = IdString::from("api-gateway");

        assert_eq!(id.as_str(), "api-gateway");
    }

    #[test]
    fn accepts_shared_owned_strings() {
        let source = Arc::new("component-catalog".to_string());
        let id = IdString::from(Arc::clone(&source));

        assert_eq!(id.as_str(), "component-catalog");
        assert!(matches!(id, IdString::Shared(_)));
    }

    #[test]
    fn compares_by_string_value() {
        let static_id = IdString::from("api-gateway");
        let shared_id = IdString::from(Arc::new("api-gateway".to_string()));

        assert_eq!(static_id, shared_id);
        assert_eq!(static_id, "api-gateway");
    }

    #[test]
    fn serializes_as_a_json_string() {
        let id = IdString::from("api-gateway");

        assert_eq!(serde_json::to_string(&id).unwrap(), r#""api-gateway""#);
    }

    #[test]
    fn accepts_ksuids() {
        let ksuid = ksuid::Ksuid::new(0, [1; 16]);
        let id = IdString::from(ksuid);

        assert_eq!(id.as_str(), ksuid.to_base62());
    }

    #[test]
    fn generates_ksuid_backed_strings() {
        let first = IdString::generate();
        let second = IdString::generate();

        assert_eq!(first.as_str().len(), 27);
        assert_ne!(first, second);
    }
}
