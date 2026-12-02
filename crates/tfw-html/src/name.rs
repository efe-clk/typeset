//! Validated tag and attribute names.
//!
//! Names are written to the output verbatim, so they are validated when they
//! are created. A name that passes validation can never break out of its tag.

use std::fmt;

/// An invalid tag or attribute name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameError {
    name: String,
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is not a valid HTML name", self.name)
    }
}

impl std::error::Error for NameError {}

/// A tag name such as `p`, `my-element` or (inside SVG) `clipPath`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct TagName(String);

impl TagName {
    /// Validates a tag name: an ASCII letter followed by ASCII letters,
    /// digits or `-`. Uppercase letters are for SVG names; HTML names are
    /// lowercase by convention.
    pub fn new(name: impl Into<String>) -> Result<Self, NameError> {
        let name = name.into();
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '-');
        if valid {
            Ok(Self(name))
        } else {
            Err(NameError { name })
        }
    }

    /// The name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An attribute name such as `href`, `aria-label` or (inside SVG) `viewBox`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AttrName(String);

impl AttrName {
    /// Validates an attribute name: an ASCII letter followed by ASCII
    /// letters, digits, `-`, `_` or `:`. Uppercase letters are for SVG names.
    pub fn new(name: impl Into<String>) -> Result<Self, NameError> {
        let name = name.into();
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'));
        if valid {
            Ok(Self(name))
        } else {
            Err(NameError { name })
        }
    }

    /// The name as a string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

// Conversions for (de)serialization; names are validated again when read.
impl TryFrom<String> for TagName {
    type Error = NameError;

    fn try_from(name: String) -> Result<Self, NameError> {
        Self::new(name)
    }
}

impl From<TagName> for String {
    fn from(name: TagName) -> Self {
        name.0
    }
}

impl TryFrom<String> for AttrName {
    type Error = NameError;

    fn try_from(name: String) -> Result<Self, NameError> {
        Self::new(name)
    }
}

impl From<AttrName> for String {
    fn from(name: AttrName) -> Self {
        name.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_tag_names() {
        for name in ["p", "h1", "my-element", "clipPath"] {
            assert!(TagName::new(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn rejects_invalid_tag_names() {
        for name in ["", "1h", "a b", "a>", "x\"", "-x", "é"] {
            assert!(TagName::new(name).is_err(), "{name}");
        }
    }

    #[test]
    fn accepts_valid_attr_names() {
        for name in [
            "href",
            "data-id",
            "aria-label",
            "xml:lang",
            "x_y",
            "viewBox",
        ] {
            assert!(AttrName::new(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn rejects_invalid_attr_names() {
        for name in ["", "on click", "a=b", "a\"", "a>", "a/", "_x"] {
            assert!(AttrName::new(name).is_err(), "{name}");
        }
    }
}
