use crate::tool::json_state::State;

const END_LIST: &[&str] = &["complete", "completed", "finished"];
const HALT_LIST: &[&str] = &[
	"abort",
	"aborted",
	"canceled",
	"cancelled",
	"crash",
	"crashed",
	"incomplete",
	"interrupted",
	"killed",
	"timed",
	"timeout",
	"truncated",
];
const TROUBLE_LIST: &[&str] = &[
	"exit",
	"fatal",
	"ignored",
	"missing",
	"skipped",
	"unreadable",
];

pub(crate) fn names_end(key: &str) -> bool {
	has_word(key, |word| END_LIST.contains(&word))
}

pub(crate) fn names_halt(key: &str) -> bool {
	has_word(key, |word| HALT_LIST.contains(&word))
}

pub(crate) fn names_trouble(key: &str) -> bool {
	names_halt(key)
		|| has_word(key, |word| {
			TROUBLE_LIST.contains(&word) || State::of(word) == Some(State::Failed)
		})
}

fn has_word(key: &str, is_wanted: impl Fn(&str) -> bool) -> bool {
	word_list(key)
		.iter()
		.any(|word| is_wanted(word) || word.strip_suffix('s').is_some_and(&is_wanted))
}

fn word_list(key: &str) -> Vec<String> {
	let mut word_list = vec![String::new()];
	let mut is_after_small = false;
	for letter in key.chars() {
		if !letter.is_alphanumeric() || (is_after_small && letter.is_uppercase()) {
			word_list.push(String::new());
		}
		is_after_small = letter.is_lowercase();
		if letter.is_alphanumeric()
			&& let Some(word) = word_list.last_mut()
		{
			word.extend(letter.to_lowercase());
		}
	}
	word_list
}
