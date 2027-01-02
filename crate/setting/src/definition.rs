use std::fmt::{self, Debug, Display, Formatter};

use crate::{Check, DirectoryRule, FileRule, PathRegex, UnitRule};

const TAKES_FOLDER: &str = "takes whole folders away";

#[derive(Clone, Copy)]
struct Canonical<'value>(&'value dyn Debug);

struct Definition<'check> {
	check: &'check Check,
	file: Option<String>,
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
		let mut field_list: Vec<(&str, &dyn Debug)> = vec![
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
		if check.start != DirectoryRule::Root {
			field_list.push(("start", &check.start));
			if check.unit == UnitRule::File {
				field_list.push(("folder", &check.folder_set));
			}
		}
		if matches!(check.unit, UnitRule::Directory(_)) && !check.own_exclude.is_empty() {
			field_list.push(("exclude", &TAKES_FOLDER));
		}
		for (key, value) in field_list {
			writeln!(f, "{key} = {text}", text = Canonical(value))?;
		}
		Ok(())
	}
}

pub(crate) fn definition_text(check: &Check, file: Option<String>) -> String {
	Definition { check, file }.to_string()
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
