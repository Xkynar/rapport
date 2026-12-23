use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("wrong master password, or the file is not a Rapport vault")]
    WrongPassword,
    #[error("a file already exists at {0}")]
    AlreadyExists(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("no person is marked as \"me\" yet")]
    NoMe,
    #[error("vault was created by a newer version of Rapport (schema {0})")]
    NewerSchema(i64),
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub(crate) fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(msg.into()))
}

/// Trims a required name and rejects it when empty.
pub(crate) fn required(field: &str, value: &str) -> Result<String> {
    let v = value.trim();
    if v.is_empty() {
        return invalid(format!("{field} must not be empty"));
    }
    Ok(v.to_string())
}

/// Checks that a -2..=2 scale value is in range.
pub(crate) fn scale(field: &str, value: i64) -> Result<i64> {
    if !(-2..=2).contains(&value) {
        return invalid(format!("{field} must be between -2 and 2, got {value}"));
    }
    Ok(value)
}

/// Turns empty optional strings into `None`.
pub(crate) fn opt(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Optional `YYYY-MM` or `YYYY-MM-DD` date; blank becomes `None`.
pub(crate) fn opt_month(field: &str, v: Option<&str>) -> Result<Option<String>> {
    let Some(v) = v.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let full = if v.len() == 7 {
        format!("{v}-01")
    } else {
        v.to_string()
    };
    crate::interactions::check_date(&full).map_err(|_| {
        Error::Invalid(format!(
            "{field} must look like YYYY-MM or YYYY-MM-DD, got {v:?}"
        ))
    })?;
    Ok(Some(v.to_string()))
}

/// Checks that `since` is not after `until` (string order works for ISO dates).
pub(crate) fn check_period(since: &Option<String>, until: &Option<String>) -> Result<()> {
    if let (Some(s), Some(u)) = (since, until) {
        if s.as_str() > u.as_str() && !s.starts_with(u.as_str()) {
            return invalid(format!("joined ({s}) must not be after left ({u})"));
        }
    }
    Ok(())
}
