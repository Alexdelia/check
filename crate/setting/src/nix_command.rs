use crate::unquoted::{is_quote, unquoted};

const COMMAND_OPTION_LIST: [&[u8]; 2] = [b"--command", b"-c"];
const COMMAND_SEPARATOR_LIST: [u8; 5] = *b";&|()";
const TEXT_OPTION_LIST: [&[u8]; 2] = [b"--run", b"-i"];

pub(crate) fn nix_command(line: &[u8]) -> Vec<&[u8]> {
	let word_list: Vec<&[u8]> = line
		.split(u8::is_ascii_whitespace)
		.filter(|word| !word.is_empty())
		.collect();
	word_list
		.iter()
		.enumerate()
		.flat_map(|(position, option)| {
			let rest = word_list
				.get(position.saturating_add(1)..)
				.unwrap_or_default();
			rest.get(..value_length(option, rest)).unwrap_or(rest)
		})
		.flat_map(|word| word.split(|byte| COMMAND_SEPARATOR_LIST.contains(byte)))
		.map(unquoted)
		.filter(|word| !word.is_empty())
		.collect()
}

fn quoted_length(quote: u8, rest: &[&[u8]]) -> usize {
	rest.iter()
		.enumerate()
		.position(|(position, word)| {
			word.last() == Some(&quote) && (position > 0 || word.len() > 1)
		})
		.map_or(rest.len(), |last| last.saturating_add(1))
}

fn value_length(option: &[u8], rest: &[&[u8]]) -> usize {
	let takes_command = COMMAND_OPTION_LIST.contains(&option);
	if !takes_command && !TEXT_OPTION_LIST.contains(&option) {
		return 0;
	}
	match rest.first().and_then(|word| word.first()) {
		Some(&first) if is_quote(first) => quoted_length(first, rest),
		_ if takes_command => rest.len(),
		_ => 1,
	}
}
