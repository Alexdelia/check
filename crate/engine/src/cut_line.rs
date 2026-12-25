const LINE_LIMIT: usize = 300;

pub(crate) fn cut_line(text: &str) -> String {
	text.char_indices().nth(LINE_LIMIT).map_or_else(
		|| text.to_owned(),
		|(end, _)| format!("{kept}...", kept = text.split_at(end).0),
	)
}
