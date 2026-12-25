const ERROR_WORD: &str = "error: ";

#[must_use]
pub fn bare_message(line: &str) -> &str {
	let text = line.trim();
	text.get(..ERROR_WORD.len())
		.filter(|start| start.eq_ignore_ascii_case(ERROR_WORD))
		.and_then(|start| text.get(start.len()..))
		.map_or(text, str::trim_start)
}
