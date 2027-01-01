use std::collections::BTreeSet;

use regex::Regex;
use serde_json::{Map, Value};

struct SchemaJudge<'schema> {
	root: &'schema Value,
}

impl SchemaJudge<'_> {
	fn fits(&self, schema: &Value, value: &Value) -> bool {
		let Value::Object(rule_map) = schema else {
			return schema != false;
		};
		rule_map.iter().all(|(name, rule)| {
			self.joined(name, rule, rule_map, value)
				.or_else(|| self.of_list(name, rule, rule_map, value))
				.or_else(|| self.of_map(name, rule, rule_map, value))
				.or_else(|| of_scalar(name, rule, value))
				.unwrap_or_else(|| panic!("the judge does not know '{name}'"))
		})
	}

	fn joined(
		&self,
		name: &str,
		rule: &Value,
		rule_map: &Map<String, Value>,
		value: &Value,
	) -> Option<bool> {
		let fits = |part: &Value| self.fits(part, value);
		Some(match name {
			"$id" | "$schema" | "additionalItems" | "definitions" | "description" | "then"
			| "title" => true,
			"$ref" => fits(pointed(self.root, rule)),
			"allOf" => list_of(rule).iter().all(fits),
			"anyOf" => list_of(rule).iter().any(fits),
			"if" => !fits(rule) || fits(&rule_map["then"]),
			"not" => !fits(rule),
			_ => return None,
		})
	}

	fn of_list(
		&self,
		name: &str,
		rule: &Value,
		rule_map: &Map<String, Value>,
		value: &Value,
	) -> Option<bool> {
		let judge: &dyn Fn(&[Value]) -> bool = match name {
			"contains" => &|list| list.iter().any(|element| self.fits(rule, element)),
			"items" => &|list| {
				list.iter().enumerate().all(|(place, element)| {
					let own = rule.as_array().map_or(rule, |first| {
						first
							.get(place)
							.unwrap_or_else(|| &rule_map["additionalItems"])
					});
					self.fits(own, element)
				})
			},
			"maxItems" => &|list| list.len() <= count(rule),
			"minItems" => &|list| list.len() >= count(rule),
			"uniqueItems" => &|list| {
				let unique: BTreeSet<String> = list.iter().map(ToString::to_string).collect();
				unique.len() == list.len()
			},
			_ => return None,
		};
		Some(value.as_array().is_none_or(|list| judge(list)))
	}

	fn of_map(
		&self,
		name: &str,
		rule: &Value,
		rule_map: &Map<String, Value>,
		value: &Value,
	) -> Option<bool> {
		let is_known = |key: &str| {
			rule_map
				.get("properties")
				.is_some_and(|known| known.get(key).is_some())
		};
		let judge: &dyn Fn(&Map<String, Value>) -> bool = match name {
			"additionalProperties" => &|map| {
				map.iter()
					.all(|(key, inner)| is_known(key) || self.fits(rule, inner))
			},
			"properties" => &|map| {
				map.iter()
					.all(|(key, inner)| rule.get(key).is_none_or(|known| self.fits(known, inner)))
			},
			"propertyNames" => &|map| {
				map.keys()
					.all(|key| self.fits(rule, &Value::from(key.as_str())))
			},
			"required" => &|map| {
				list_of(rule)
					.iter()
					.all(|key| map.contains_key(key.as_str().unwrap()))
			},
			_ => return None,
		};
		Some(value.as_object().is_none_or(judge))
	}
}

pub(crate) fn accepts(root: &Value, value: &Value) -> bool {
	SchemaJudge { root }.fits(root, value)
}

fn count(rule: &Value) -> usize {
	usize::try_from(rule.as_u64().unwrap()).unwrap()
}

fn is_match(pattern: &str, text: &str) -> bool {
	Regex::new(pattern).unwrap().is_match(text)
}

fn is_type(name: &str, value: &Value) -> bool {
	match name {
		"array" => value.is_array(),
		"boolean" => value.is_boolean(),
		"integer" => value.is_i64(),
		"number" => value.is_number(),
		"object" => value.is_object(),
		"string" => value.is_string(),
		other => panic!("unknown type {other}"),
	}
}

fn list_of(rule: &Value) -> &[Value] {
	rule.as_array().unwrap()
}

fn number_of(rule: &Value) -> f64 {
	rule.as_f64().unwrap()
}

fn of_scalar(name: &str, rule: &Value, value: &Value) -> Option<bool> {
	let text = value.as_str();
	let number = value.as_f64();
	Some(match name {
		"enum" => list_of(rule).contains(value),
		"maxLength" => text.is_none_or(|found| found.chars().count() <= count(rule)),
		"maximum" => number.is_none_or(|found| found <= number_of(rule)),
		"minLength" => text.is_none_or(|found| found.chars().count() >= count(rule)),
		"minimum" => number.is_none_or(|found| found >= number_of(rule)),
		"pattern" => text.is_none_or(|found| is_match(text_of(rule), found)),
		"type" => is_type(text_of(rule), value),
		_ => return None,
	})
}

fn pointed<'schema>(root: &'schema Value, rule: &Value) -> &'schema Value {
	root.pointer(text_of(rule).strip_prefix('#').unwrap())
		.unwrap()
}

fn text_of(rule: &Value) -> &str {
	rule.as_str().unwrap()
}
