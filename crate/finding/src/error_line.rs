use crate::bare_message;
use crate::byte_text::readable;

pub(crate) fn error_line(error_text: &str, shown: Option<&str>) -> Option<String> {
	let is_shown = |line: &str| shown.is_none_or(|text| text.contains(&readable(line)));
	let line_list = || {
		error_text
			.lines()
			.map(str::trim)
			.filter(|line| !line.is_empty())
	};
	line_list()
		.find(|line| bare_message(line) != *line && is_shown(line))
		.or_else(|| line_list().find(|line| is_shown(line)))
		.map(readable)
}
