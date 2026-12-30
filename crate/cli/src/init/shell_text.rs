use super::command_line::program_name;

const ARGUMENT_SIGN_LIST: [&str; 6] = ["$@", "$*", "$1", "${@", "${*", "${1"];
const LEADING_WORD_LIST: [&str; 13] = [
	"!", "command", "do", "elif", "else", "env", "exec", "if", "then", "time", "until", "while",
	"{",
];
const PROGRAM_LIST: [&str; 5] = ["bash", "dash", "ksh", "sh", "zsh"];
const QUOTE_LIST: [char; 2] = ['"', '\''];
const TEXT_LETTER: char = 'c';
const WALL_LIST: [char; 7] = [';', '&', '|', '\n', '(', ')', '`'];

#[derive(Clone, Copy, Debug)]
pub(super) struct ShellText<'argv> {
	text: &'argv str,
}

impl<'argv> ShellText<'argv> {
	pub(super) fn command_list(&self) -> Vec<Vec<String>> {
		self.text
			.split(WALL_LIST)
			.map(|command| {
				command
					.split_whitespace()
					.map(|word| word.trim_matches(QUOTE_LIST))
					.skip_while(|word| LEADING_WORD_LIST.contains(word) || word.contains('='))
					.map(str::to_owned)
					.collect()
			})
			.collect()
	}

	pub(super) fn find(argv: &'argv [String]) -> Option<Self> {
		let (program, rest) = argv.split_first()?;
		if !PROGRAM_LIST.contains(&program_name(program)) {
			return None;
		}
		let position = rest.iter().position(|word| {
			word.strip_prefix('-').is_some_and(|letter_list| {
				!letter_list.starts_with('-') && letter_list.contains(TEXT_LETTER)
			})
		})?;
		rest.get(position.saturating_add(1))
			.map(|text| Self { text })
	}

	pub(super) fn takes_file(&self) -> bool {
		ARGUMENT_SIGN_LIST
			.iter()
			.any(|sign| self.text.contains(sign))
	}
}
