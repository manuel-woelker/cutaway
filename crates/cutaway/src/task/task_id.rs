use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::id_string::IdString;

/// Stable identifier for a task in a Cutaway inventory.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct TaskId(IdString);

impl TaskId {
    /// Returns the task ID as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Generates a fresh KSUID-backed task ID.
    pub fn generate() -> Self {
        Self(IdString::generate())
    }
}

impl From<&'static str> for TaskId {
    fn from(value: &'static str) -> Self {
        Self(IdString::from(value))
    }
}

impl From<Arc<String>> for TaskId {
    fn from(value: Arc<String>) -> Self {
        Self(IdString::from(value))
    }
}

impl From<String> for TaskId {
    fn from(value: String) -> Self {
        Self(IdString::from(value))
    }
}

impl From<IdString> for TaskId {
    fn from(value: IdString) -> Self {
        Self(value)
    }
}

impl From<ksuid::Ksuid> for TaskId {
    fn from(value: ksuid::Ksuid) -> Self {
        Self(IdString::from(value))
    }
}

impl<'de> Deserialize<'de> for TaskId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::from)
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq<&str> for TaskId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<TaskId> for &str {
    fn eq(&self, other: &TaskId) -> bool {
        *self == other.as_str()
    }
}

#[cfg(test)]
mod tests {
    use crate::TaskId;

    #[test]
    fn serializes_as_json_string() {
        let id = TaskId::from("http.request");

        assert_eq!(serde_json::to_string(&id).unwrap(), r#""http.request""#);
    }

    #[test]
    fn deserializes_from_json_string() {
        let id: TaskId = serde_json::from_str(r#""http.request""#).unwrap();

        assert_eq!(id, "http.request");
    }

    #[test]
    fn generates_ksuid_backed_task_ids() {
        let first = TaskId::generate();
        let second = TaskId::generate();

        assert_eq!(first.as_str().len(), 27);
        assert_ne!(first, second);
    }
}
