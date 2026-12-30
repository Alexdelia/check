use finding::Parser;

use crate::SettingError;
use crate::check_key::unknown_key;
use crate::closest::suggestion;
use crate::entry::Entry;
use crate::running_version::not_known;

const PARSER_TYPE: &str = "a parser name or { pattern = \"..\" }";
const PATTERN_KEY: &str = "pattern";
const PATTERN_SAMPLE: &str =
	r"for example parser = { pattern = '(?P<path>.+):(?P<line>\d+): (?P<message>.+)' }";

pub(crate) fn parser(entry: &Entry<'_>) -> Result<Parser, SettingError> {
	if entry.value.get_ref().is_str() {
		return named_parser(entry);
	}
	let entry_list = entry.table(PARSER_TYPE)?;
	if let Some(unknown) = entry_list.iter().find(|inner| inner.key != PATTERN_KEY) {
		return Err(unknown_key(unknown, &[PATTERN_KEY]));
	}
	entry_list.first().map_or_else(
		|| {
			Err(entry
				.error(format!("a parser table needs the key '{PATTERN_KEY}'"))
				.with_help(PATTERN_SAMPLE))
		},
		pattern_parser,
	)
}

fn named_parser(entry: &Entry<'_>) -> Result<Parser, SettingError> {
	let name = entry.string()?;
	Parser::from_name(&name).ok_or_else(|| {
		let name_list = Parser::name_list();
		suggestion(&name, name_list).map_or_else(
			|| {
				entry
					.error(not_known("parser", &name))
					.with_help(format!("parsers: {list}", list = name_list.join(", ")))
			},
			|guess| {
				entry
					.error(format!("unknown parser '{name}'"))
					.with_help(guess)
			},
		)
	})
}

fn pattern_parser(pattern: &Entry<'_>) -> Result<Parser, SettingError> {
	let text = pattern.text()?;
	match Parser::pattern_error(&text) {
		Some(cause) => Err(pattern.error(format!("pattern '{text}': {cause}"))),
		None => Ok(Parser::Pattern(text)),
	}
}
