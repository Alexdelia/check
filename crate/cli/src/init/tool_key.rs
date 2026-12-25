use toml::{Table, Value};

use super::command_line::is_store_path;
use super::config_file::config_file;
use super::repository_view::RepositoryView;
use super::tool_rule::ToolRule;

const DENIED_WARNING_LIST: [&[&str]; 4] = [
	&["--deny", "warnings"],
	&["-D", "warnings"],
	&["--deny=warnings"],
	&["-Dwarnings"],
];
const HERE: &str = ".";
const OPTION_END: &str = "--";
const PACKAGE_FLAG_LIST: [&str; 3] = ["--manifest-path", "--package", "-p"];

#[derive(Debug, Default)]
struct Reading {
	argument_list: Vec<String>,
	end_list: Vec<String>,
	key_table: Table,
	positional_list: Vec<String>,
}

impl Reading {
	fn table(self, rule: &ToolRule) -> Result<Table, String> {
		let mut table = self.key_table;
		if let Some(word) = self
			.argument_list
			.iter()
			.chain(&self.end_list)
			.find(|word| is_store_path(word))
		{
			return Err(format!("its argument {word} is only in the nix store"));
		}
		if !self.argument_list.is_empty() {
			let chooses_package = self
				.argument_list
				.iter()
				.any(|word| PACKAGE_FLAG_LIST.contains(&word.as_str()));
			let default_list = if chooses_package {
				&[]
			} else {
				rule.default_list
			};
			let whole: Vec<String> = default_list
				.iter()
				.map(|&word| word.to_owned())
				.chain(self.argument_list)
				.collect();
			drop(table.insert("argument".to_owned(), Value::from(whole)));
		}
		if let Some(key) = rule.end_key.filter(|_| !self.end_list.is_empty()) {
			drop(table.insert(key.to_owned(), Value::from(self.end_list)));
		}
		if let Some(key) = rule
			.positional_key
			.filter(|_| !self.positional_list.is_empty())
		{
			drop(table.insert(key.to_owned(), Value::from(self.positional_list)));
		}
		Ok(table)
	}

	fn take<'word>(
		&mut self,
		rule: &ToolRule,
		word: &str,
		after: &'word [String],
		view: &RepositoryView,
	) -> Result<&'word [String], String> {
		let (flag, joined) = match word.split_once('=') {
			Some((flag, value)) if word.starts_with('-') => (flag, Some(value)),
			_ => (word, None),
		};
		let next = joined.or_else(|| after.first().map(String::as_str));
		let following = if joined.is_some() {
			after
		} else {
			after.get(1..).unwrap_or_default()
		};
		if rule.config_flag_list.contains(&flag) {
			let given = next.ok_or_else(|| format!("{flag} has no value"))?;
			if let Some(path) = config_file(view, given)? {
				drop(self.key_table.insert("config".to_owned(), path.into()));
			}
			return Ok(following);
		}
		if let Some(&(_, key)) = rule.option_list.iter().find(|&&(known, _)| known == flag) {
			let given = next.ok_or_else(|| format!("{flag} has no value"))?;
			drop(
				self.key_table
					.insert(key.to_owned(), option_value(key, given)),
			);
			return Ok(following);
		}
		if rule.covered_pair_list.contains(&flag) {
			return Ok(following);
		}
		if next.is_some_and(|value| {
			rule.covered_list
				.contains(&format!("{flag}={value}").as_str())
		}) {
			return Ok(following);
		}
		if let Some(attribute) = rule
			.positional_key
			.and_then(|_| word.strip_prefix(HERE)?.strip_prefix('#'))
		{
			self.positional_list.push(attribute.to_owned());
			return Ok(after);
		}
		if word != HERE && !rule.covered_list.contains(&flag) {
			self.argument_list.push(word.to_owned());
		}
		Ok(after)
	}
}

pub(crate) fn tool_key(
	rule: &ToolRule,
	word_list: &[String],
	view: &RepositoryView,
) -> Result<Table, String> {
	let mut reading = Reading::default();
	let mut rest = word_list;
	while let Some((word, after)) = rest.split_first() {
		if word == OPTION_END && (rule.end_key.is_some() || is_last(after)) {
			reading.end_list = without_denied_warning(after);
			break;
		}
		rest = reading.take(rule, word, after, view)?;
	}
	reading.table(rule)
}

const fn is_last(after: &[String]) -> bool {
	after.is_empty()
}

fn option_value(key: &str, given: &str) -> Value {
	if matches!(key, "edition" | "profile") {
		return Value::from(given);
	}
	given.parse::<i64>().map_or_else(
		|_| {
			given
				.parse::<f64>()
				.map_or_else(|_| Value::from(given), Value::from)
		},
		Value::from,
	)
}

fn without_denied_warning(word_list: &[String]) -> Vec<String> {
	let mut kept = Vec::new();
	let mut rest = word_list;
	while let Some((word, after)) = rest.split_first() {
		let denied = DENIED_WARNING_LIST.into_iter().find(|wanted| {
			rest.len() >= wanted.len() && wanted.iter().zip(rest).all(|(left, right)| left == right)
		});
		if denied.is_none() {
			kept.push(word.clone());
		}
		rest = denied.map_or(after, |wanted| rest.get(wanted.len()..).unwrap_or_default());
	}
	kept
}
