use std::path::Path;

use finding::Finding;

const NEWLINE: u8 = b'\n';
const NOT_FORMATTED: &str = "not formatted";

pub(crate) fn difference(path: &Path, judged: &[u8], content: &[u8]) -> Finding {
	Finding::error(NOT_FORMATTED)
		.at(path)
		.line(first_line(judged, content))
}

pub(crate) fn first_line(judged: &[u8], content: &[u8]) -> u32 {
	let shared = judged
		.iter()
		.zip(content)
		.take_while(|(left, right)| left == right)
		.count();
	let line = newline_count(judged.iter().take(shared)).saturating_add(1);
	u32::try_from(line.min(last_line(judged))).unwrap_or(u32::MAX)
}

pub(crate) fn is_blank(content: &[u8]) -> bool {
	content.iter().all(u8::is_ascii_whitespace)
}

fn last_line(content: &[u8]) -> usize {
	let open_line = usize::from(!content.ends_with(&[NEWLINE]));
	newline_count(content.iter())
		.saturating_add(open_line)
		.max(1)
}

fn newline_count<'byte, I>(content: I) -> usize
where
	I: Iterator<Item = &'byte u8>,
{
	content.filter(|byte| **byte == NEWLINE).count()
}
