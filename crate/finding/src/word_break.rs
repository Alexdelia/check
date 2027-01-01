pub(crate) const fn is_slash(character: char) -> bool {
	matches!(character, '/' | '\\')
}

pub(crate) fn is_word_break(character: char) -> bool {
	if character.is_ascii() {
		character.is_ascii_whitespace()
			|| is_slash(character)
			|| matches!(
				character,
				'"' | '\''
					| '`'
					| '('
					| ')'
					| '['
					| ']'
					| '{'
					| '}'
					| '<'
					| '>'
					| '|'
					| ','
					| ';'
					| '='
					| ':'
					| '*'
					| '#'
			)
	} else {
		!character.is_alphanumeric()
	}
}

pub(crate) fn last_word(path: &str) -> &str {
	path.rsplit(is_word_break).next().unwrap_or(path)
}
