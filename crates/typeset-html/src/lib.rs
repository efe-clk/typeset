//! Typst-independent HTML document model.
//!
//! Holds the DOM intermediate representation and the serializer that escapes
//! all text and attribute values by construction. Unescaped markup can only
//! enter a document through an explicit [`Node::Raw`]. This crate must never
//! depend on any `typst-*` crate.

mod dom;
pub mod guard;
mod minify;
mod name;
mod nesting;
mod serialize;
mod slug;

pub use dom::{Element, Node};
pub use minify::minify;
pub use name::{AttrName, NameError, TagName};
pub use nesting::repair_nesting;
pub use serialize::{escape_attr, escape_text, serialize};
pub use slug::slug;
