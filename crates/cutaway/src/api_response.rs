use serde::Serialize;

use crate::api_error::ApiError;

/// Standard response envelope for every Cutaway API response.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApiResponse<T>
where
    T: Serialize,
{
    /// Application-level error, if the request failed.
    pub error: Option<ApiError>,

    /// Response data, if the request succeeded.
    pub data: Option<T>,
}

impl<T> ApiResponse<T>
where
    T: Serialize,
{
    /// Creates a successful response envelope.
    pub fn success(data: T) -> Self {
        Self {
            error: None,
            data: Some(data),
        }
    }
}

impl ApiResponse<()> {
    /// Creates an error response envelope.
    pub fn error(error: ApiError) -> Self {
        Self {
            error: Some(error),
            data: None,
        }
    }
}
