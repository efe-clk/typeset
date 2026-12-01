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

/// A lowercase HTML tag name such as `p` or `my-element`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TagName(String);

impl TagName {
    /// Validates a tag name: an ASCII lowercase letter followed by ASCII
    /// lowercase letters, digits or `-`.
    pub fn new(name: impl Into<String>) -> Result<Self, NameError> {
        let name = name.into();
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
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

/// A lowercase HTML attribute name such as `href`, `data-id` or `aria-label`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AttrName(String);

impl AttrName {
    /// Validates an attribute name: an ASCII lowercase letter followed by ASCII
    /// lowercase letters, digits, `-`, `_` or `:`.
    pub fn new(name: impl Into<String>) -> Result<Self, NameError> {
        let name = name.into();
        let mut chars = name.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | ':')
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_tag_names() {
        for name in ["p", "h1", "my-element"] {
            assert!(TagName::new(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn rejects_invalid_tag_names() {
        for name in ["", "1h", "P", "a b", "a>", "x\"", "-x", "é"] {
            assert!(TagName::new(name).is_err(), "{name}");
        }
    }

    #[test]
    fn accepts_valid_attr_names() {
        for name in ["href", "data-id", "aria-label", "xml:lang", "x_y"] {
            assert!(AttrName::new(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn rejects_invalid_attr_names() {
        for name in ["", "on click", "a=b", "a\"", "a>", "a/", "Href", "_x"] {
            assert!(AttrName::new(name).is_err(), "{name}");
        }
    }
}
