use std::path::Path;

const ENV_PROGRAM: &str = "env";
const STORE: &str = "/nix/store/";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CommandLine {
	pub env_list: Vec<(String, String)>,
	pub word_list: Vec<String>,
}

impl CommandLine {
	pub(crate) fn read(entry: &str, argument_list: &[String]) -> Option<Self> {
		let mut word_list = split(entry)?;
		word_list.extend(argument_list.iter().cloned());
		let start = usize::from(
			word_list
				.first()
				.is_some_and(|word| program_name(word) == ENV_PROGRAM),
		);
		let env_list: Vec<(String, String)> = word_list
			.iter()
			.skip(start)
			.map_while(|word| assignment(word))
			.collect();
		let command_start = if start == 1 || !env_list.is_empty() {
			start.saturating_add(env_list.len())
		} else {
			0
		};
		Some(Self {
			env_list,
			word_list: word_list.split_off(command_start.min(word_list.len())),
		})
	}
}

pub(crate) fn is_store_path(word: &str) -> bool {
	word.contains(STORE)
}

pub(crate) fn program_name(word: &str) -> &str {
	Path::new(word)
		.file_name()
		.and_then(|name| name.to_str())
		.unwrap_or(word)
}

fn assignment(word: &str) -> Option<(String, String)> {
	let (name, value) = word.split_once('=')?;
	let is_name = !name.is_empty()
		&& name
			.chars()
			.all(|letter| letter.is_ascii_alphanumeric() || letter == '_');
	is_name.then(|| (name.to_owned(), value.to_owned()))
}

fn split(text: &str) -> Option<Vec<String>> {
	let mut word_list = Vec::new();
	let mut word: Option<String> = None;
	let mut quote = None;
	let mut letter_iter = text.chars();
	while let Some(letter) = letter_iter.next() {
		match (quote, letter) {
			(Some(open), _) if letter == open => quote = None,
			(None, '"' | '\'') => {
				quote = Some(letter);
				let _: &mut String = word.get_or_insert_default();
			}
			(None | Some('"'), '\\') => word.get_or_insert_default().push(letter_iter.next()?),
			(None, _) if letter.is_whitespace() => word_list.extend(word.take()),
			_ => word.get_or_insert_default().push(letter),
		}
	}
	word_list.extend(word);
	quote.is_none().then_some(word_list)
}
