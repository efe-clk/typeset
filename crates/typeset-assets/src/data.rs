//! The site's data files as modules of its scripts:
//! `import team from "typeset/data/team"`. The data goes into the script; its
//! type is read from the data itself.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::Value;

/// The start of the modules' names.
pub(crate) const PREFIX: &str = "typeset/data/";

/// The data files by name: `team`, `org/units`.
pub(crate) type Data = BTreeMap<String, Arc<Value>>;

/// Objects with more fields than this are tables by a key, not records.
const MOST_FIELDS: usize = 100;

/// The code of the module `typeset/data/<name>`.
pub(crate) fn code(value: &Value) -> String {
    format!("export default {value};\n")
}

/// What to say when there is no data file for a module.
pub(crate) fn missing(module: &str, data: &Data) -> String {
    let names: Vec<&str> = data.keys().map(String::as_str).collect();
    format!(
        "there is no data file for `{module}`; {}",
        if names.is_empty() {
            "the site has none (they are in `data/`)".to_owned()
        } else {
            format!("data files: {}", names.join(", "))
        }
    )
}

/// The declarations of every data file's module, for `tsc` and editors; the
/// types are those of `known`, or read from the data.
pub(crate) fn types(data: &Data, known: &BTreeMap<String, String>) -> String {
    let mut text = String::new();
    for (name, value) in data {
        let kind = known.get(name).cloned().unwrap_or_else(|| {
            let mut kind = Kind::default();
            kind.add(value);
            kind.describe(1)
        });
        text += &format!(
            "declare module {} {{\n  const data: {kind};\n  export default data;\n}}\n",
            Value::from(format!("{PREFIX}{name}")),
        );
    }
    text
}

/// What values at one place of the data are.
#[derive(Default)]
struct Kind {
    null: bool,
    bool: bool,
    number: bool,
    string: bool,
    /// The items of the arrays here.
    array: Option<Box<Kind>>,
    /// How many objects are here, and in how many each field is.
    objects: usize,
    fields: BTreeMap<String, (usize, Kind)>,
}

impl Kind {
    fn add(&mut self, value: &Value) {
        match value {
            Value::Null => self.null = true,
            Value::Bool(_) => self.bool = true,
            Value::Number(_) => self.number = true,
            Value::String(_) => self.string = true,
            Value::Array(items) => {
                let kind = self.array.get_or_insert_default();
                for item in items {
                    kind.add(item);
                }
            }
            Value::Object(object) => {
                self.objects += 1;
                for (name, value) in object {
                    let (count, kind) = self.fields.entry(name.clone()).or_default();
                    *count += 1;
                    kind.add(value);
                }
            }
        }
    }

    /// Everything `other` is, too.
    fn merge(&mut self, other: Self) {
        self.null |= other.null;
        self.bool |= other.bool;
        self.number |= other.number;
        self.string |= other.string;
        if let Some(items) = other.array {
            self.array.get_or_insert_default().merge(*items);
        }
        self.objects += other.objects;
        for (name, (count, kind)) in other.fields {
            let (known, own) = self.fields.entry(name).or_default();
            *known += count;
            own.merge(kind);
        }
    }

    fn describe(self, depth: usize) -> String {
        let mut parts = Vec::new();
        for (is, name) in [
            (self.string, "string"),
            (self.number, "number"),
            (self.bool, "boolean"),
        ] {
            if is {
                parts.push(name.to_owned());
            }
        }
        if let Some(items) = self.array {
            parts.push(format!("readonly ({})[]", items.describe(depth)));
        }
        if self.objects > 0 {
            parts.push(if self.fields.len() > MOST_FIELDS {
                let mut all = Self::default();
                for (_, (_, kind)) in self.fields {
                    all.merge(kind);
                }
                format!("{{ readonly [key: string]: {} }}", all.describe(depth))
            } else {
                let indent = "  ".repeat(depth + 1);
                let mut text = String::from("{\n");
                for (name, (count, kind)) in self.fields {
                    let optional = if count < self.objects { "?" } else { "" };
                    text += &format!(
                        "{indent}readonly {}{optional}: {};\n",
                        Value::from(name),
                        kind.describe(depth + 1)
                    );
                }
                text + &"  ".repeat(depth) + "}"
            });
        }
        if self.null {
            parts.push("null".into());
        }
        if parts.is_empty() {
            // The items of an empty array.
            return "unknown".into();
        }
        parts.join(" | ")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn types_come_from_the_data() {
        let data = Data::from([(
            "org/team".to_owned(),
            Arc::new(json!({
                "members": [
                    {"name": "a", "age": 3, "tags": []},
                    {"name": "b", "age": null, "tags": ["x"], "lead": true},
                ],
                "none": [],
            })),
        )]);
        assert_eq!(
            types(&data, &BTreeMap::new()),
            r#"declare module "typeset/data/org/team" {
  const data: {
    readonly "members": readonly ({
      readonly "age": number | null;
      readonly "lead"?: boolean;
      readonly "name": string;
      readonly "tags": readonly (string)[];
    })[];
    readonly "none": readonly (unknown)[];
  };
  export default data;
}
"#
        );
    }

    #[test]
    fn a_table_by_key_is_a_record() {
        let table: serde_json::Map<String, Value> = (0..200)
            .map(|i| (format!("k{i}"), json!({ "n": i })))
            .collect();
        let data = Data::from([("t".to_owned(), Arc::new(Value::Object(table)))]);
        let types = types(&data, &BTreeMap::from([("x".into(), "y".into())]));
        assert!(types.contains("readonly [key: string]: {"), "{types}");
        assert!(!types.contains("k1"), "{types}");
    }
}
