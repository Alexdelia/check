use std::ffi::OsString;

use app::AppId;

use crate::command::Cli;

const MARKUP_FLAG: &str = "--markup";
const VALUE_FLAG_LIST: [&str; 3] = ["--color", "--glyphs", "--live"];
const VALUE_TIP: &str = "as a value, use '";

pub(crate) fn has_value_tip(text: &str) -> bool {
	text.contains(VALUE_TIP)
}

pub(crate) fn usage_error(app: AppId, argument_list: &[OsString]) -> Option<clap::Error> {
	app::command::<Cli>(app, cli_core::augment)
		.try_get_matches_from(without_leading_output_flag(argument_list))
		.err()
}

fn without_leading_output_flag(argument_list: &[OsString]) -> Vec<OsString> {
	let mut rest = argument_list.iter().skip(1).peekable();
	while let Some(word) = rest.peek().and_then(|word| word.to_str()) {
		let takes_value = VALUE_FLAG_LIST.contains(&word);
		let attached = word
			.split_once('=')
			.is_some_and(|(name, _)| VALUE_FLAG_LIST.contains(&name));
		if !(takes_value || attached || word == MARKUP_FLAG) {
			break;
		}
		let _: Option<&OsString> = rest.next();
		if takes_value {
			let _: Option<&OsString> = rest.next();
		}
	}
	argument_list
		.first()
		.into_iter()
		.chain(rest)
		.cloned()
		.collect()
}
