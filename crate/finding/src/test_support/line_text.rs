pub(crate) fn line_text(count: u32, line: impl Fn(u32) -> String) -> String {
	(1..=count).map(line).collect::<Vec<String>>().concat()
}
