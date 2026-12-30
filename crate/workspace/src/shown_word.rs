use std::path::Path;

const PLAIN_SIGN_LIST: [char; 8] = ['%', '+', ',', '-', '.', '/', ':', '_'];

#[must_use]
pub fn shown_word(path: &Path) -> String {
	let text = path.display().to_string();
	let is_plain = |letter: char| letter.is_alphanumeric() || PLAIN_SIGN_LIST.contains(&letter);
	if !text.is_empty() && text.chars().all(is_plain) {
		text
	} else {
		format!("'{text}'", text = text.replace('\'', "'\\''"))
	}
}
