use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::id_string::IdString;

/// Stable identifier for one task execution.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct TaskExecutionId(IdString);

impl TaskExecutionId {
    /// Returns the task execution ID as a string slice.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Generates a fresh KSUID-backed task execution ID.
    pub fn generate() -> Self {
        Self(IdString::generate())
    }
}

impl From<&'static str> for TaskExecutionId {
    fn from(value: &'static str) -> Self {
        Self(IdString::from(value))
    }
}

impl From<Arc<String>> for TaskExecutionId {
    fn from(value: Arc<String>) -> Self {
        Self(IdString::from(value))
    }
}

impl From<String> for TaskExecutionId {
    fn from(value: String) -> Self {
        Self(IdString::from(value))
    }
}

impl From<IdString> for TaskExecutionId {
    fn from(value: IdString) -> Self {
        Self(value)
    }
}

impl From<ksuid::Ksuid> for TaskExecutionId {
    fn from(value: ksuid::Ksuid) -> Self {
        Self(IdString::from(value))
    }
}

impl<'de> Deserialize<'de> for TaskExecutionId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        String::deserialize(deserializer).map(Self::from)
    }
}

impl fmt::Display for TaskExecutionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl PartialEq<&str> for TaskExecutionId {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}
