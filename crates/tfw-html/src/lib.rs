//! Typst-independent HTML document model.
//!
//! Holds the DOM intermediate representation, the serializer that escapes all
//! text and attribute values by construction, and the transform pass
//! infrastructure. This crate must never depend on any `typst-*` crate.
