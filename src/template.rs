//! Per-item placeholders.
//!
//! Wormation evaluates whole-node expressions (`{{ $json.sku }}`) once per node
//! run, using the first input item. To address every input item the node also
//! accepts single-brace placeholders in its text settings, resolved against the
//! item that is being processed:
//!
//! * `{sku}`, `{customer.email}`, `{items.0.sku}` – a field path of the item
//! * `{$json}` – the whole item
//! * `{$index}` – the zero-based item index
//!
//! When a JSON string value consists of exactly one placeholder, the value is
//! replaced by the referenced JSON value (keeping numbers, objects and arrays).

use serde_json::Value;

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$'
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | '-')
}

/// Looks up a dotted path (`a.b.0.c`) in an item.
pub fn lookup<'a>(item: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = item;
    for segment in path.split('.') {
        current = match current {
            Value::Object(map) => map.get(segment)?,
            Value::Array(list) => list.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current)
}

pub struct Scope<'a> {
    pub item: &'a Value,
    pub index: usize,
}

impl Scope<'_> {
    fn resolve(&self, name: &str) -> Result<Value, String> {
        match name {
            "$json" => Ok(self.item.clone()),
            "$index" => Ok(Value::from(self.index)),
            path => {
                let path = path.strip_prefix("$json.").unwrap_or(path);
                lookup(self.item, path).cloned().ok_or_else(|| {
                    format!(
                        "placeholder {{{name}}} not found in input item {}",
                        self.index
                    )
                })
            }
        }
    }

    /// Splits `text` into literal and placeholder parts.
    fn parts<'t>(&self, text: &'t str) -> Vec<Part<'t>> {
        let mut parts = Vec::new();
        let mut literal_start = 0;
        let mut chars = text.char_indices().peekable();
        while let Some((start, c)) = chars.next() {
            if c != '{' {
                continue;
            }
            let name_start = start + 1;
            let Some(&(_, first)) = chars.peek() else {
                break;
            };
            if !is_name_start(first) {
                continue;
            }
            let mut end = None;
            for (index, next) in text[name_start..].char_indices() {
                if next == '}' {
                    end = Some(name_start + index);
                    break;
                }
                if !is_name_char(next) {
                    break;
                }
            }
            if let Some(end) = end {
                if literal_start < start {
                    parts.push(Part::Literal(&text[literal_start..start]));
                }
                parts.push(Part::Placeholder(&text[name_start..end]));
                literal_start = end + 1;
                while chars.peek().is_some_and(|(index, _)| *index <= end) {
                    chars.next();
                }
            }
        }
        if literal_start < text.len() {
            parts.push(Part::Literal(&text[literal_start..]));
        }
        parts
    }

    /// Resolves placeholders inside a text setting.
    pub fn render(&self, text: &str) -> Result<String, String> {
        let mut out = String::with_capacity(text.len());
        for part in self.parts(text) {
            match part {
                Part::Literal(literal) => out.push_str(literal),
                Part::Placeholder(name) => match self.resolve(name)? {
                    Value::String(value) => out.push_str(&value),
                    Value::Null => {}
                    other => out.push_str(&other.to_string()),
                },
            }
        }
        Ok(out)
    }

    /// Resolves placeholders in every string of a JSON value.
    pub fn render_json(&self, value: &Value) -> Result<Value, String> {
        Ok(match value {
            Value::String(text) => {
                let parts = self.parts(text);
                if let [Part::Placeholder(name)] = parts.as_slice() {
                    self.resolve(name)?
                } else {
                    Value::String(self.render(text)?)
                }
            }
            Value::Array(list) => Value::Array(
                list.iter()
                    .map(|value| self.render_json(value))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, value)| Ok((key.clone(), self.render_json(value)?)))
                    .collect::<Result<_, String>>()?,
            ),
            other => other.clone(),
        })
    }
}

enum Part<'t> {
    Literal(&'t str),
    Placeholder(&'t str),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_text_placeholders() {
        let item = json!({"sku": "MH01/XS", "qty": 3, "customer": {"email": "a@b.c"}, "lines": [{"sku": "X"}]});
        let scope = Scope {
            item: &item,
            index: 4,
        };
        assert_eq!(
            scope.render("V1/products/{sku}").unwrap(),
            "V1/products/MH01/XS"
        );
        assert_eq!(
            scope
                .render("{customer.email}|{qty}|{lines.0.sku}|{$index}")
                .unwrap(),
            "a@b.c|3|X|4"
        );
        assert_eq!(scope.render("{$json.sku}").unwrap(), "MH01/XS");
        assert_eq!(
            scope.render("plain {not a placeholder} {1} {").unwrap(),
            "plain {not a placeholder} {1} {"
        );
        assert!(scope.render("{missing}").unwrap_err().contains("{missing}"));
    }

    #[test]
    fn renders_json_preserving_types() {
        let item = json!({"sku": "A", "qty": 3, "address": {"city": "Berlin"}});
        let scope = Scope {
            item: &item,
            index: 0,
        };
        let template = json!({"product": {"sku": "{sku}", "qty": "{qty}", "label": "{sku}-{qty}"}, "address": "{address}", "all": "{$json}", "n": 1});
        assert_eq!(
            scope.render_json(&template).unwrap(),
            json!({"product": {"sku": "A", "qty": 3, "label": "A-3"}, "address": {"city": "Berlin"}, "all": item, "n": 1})
        );
    }

    #[test]
    fn leaves_json_braces_alone() {
        let item = json!({});
        let scope = Scope {
            item: &item,
            index: 0,
        };
        assert_eq!(scope.render("{\"a\":1}").unwrap(), "{\"a\":1}");
    }
}
