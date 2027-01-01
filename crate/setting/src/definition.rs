use std::fmt::{self, Debug, Display, Formatter};

use crate::{Check, FileRule, PathRegex};

#[derive(Clone, Copy)]
struct Canonical<'value>(&'value dyn Debug);

struct Definition<'check> {
	check: &'check Check,
	file: Option<String>,
}

impl Check {
	#[must_use]
	pub fn definition(&self) -> String {
		Definition {
			check: self,
			file: Some(rule_text(&self.file)),
		}
		.to_string()
	}

	#[must_use]
	pub fn file_definition(&self) -> String {
		Definition {
			check: self,
			file: None,
		}
		.to_string()
	}
}

impl Display for Canonical<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		Debug::fmt(self.0, f)
	}
}

impl Display for Definition<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		let check = self.check;
		let counted = check.counted.as_ref().map(rule_text);
		let input = check.input.as_ref().map(rule_text);
		let field_list: [(&str, &dyn Debug); 12] = [
			("cache", &check.cache),
			("counted", &counted),
			("directory", &check.directory),
			("env", &check.env_map),
			("file", &self.file),
			("input", &input),
			("kind", &check.kind),
			("network", &check.network),
			("pass_env", &check.pass_env_list),
			("promise", &check.promise),
			("recorded", &check.recorded),
			("unit", &check.unit),
		];
		for (key, value) in field_list {
			writeln!(f, "{key} = {text}", text = Canonical(value))?;
		}
		Ok(())
	}
}

fn regex_text(regex_list: &[PathRegex]) -> String {
	let text_list: Vec<&str> = regex_list.iter().map(PathRegex::text).collect();
	if text_list.is_empty() {
		String::new()
	} else {
		format!(" & {text}", text = Canonical(&text_list))
	}
}

pub(crate) fn rule_text(rule: &FileRule) -> String {
	let layer_list: Vec<_> = rule
		.partial_exclude_list
		.iter()
		.chain(Some(rule.global_exclude.as_ref()).filter(|exclude| !exclude.is_plain()))
		.map(|partial| (&partial.pattern_list, regex_text(&partial.regex_list)))
		.collect();
	let addition = rule
		.addition
		.as_deref()
		.map_or_default(|addition| format!(" + {text}", text = rule_text(addition)));
	format!(
		"{pattern} {layer} {shebang} {text}{condition}{addition}",
		condition = regex_text(&rule.condition_list),
		layer = Canonical(&layer_list),
		pattern = Canonical(&rule.pattern_list),
		shebang = Canonical(&rule.shebang_list),
		text = rule.text
	)
}
