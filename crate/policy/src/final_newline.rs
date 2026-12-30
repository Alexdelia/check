use std::path::Path;

use crate::line::{ends_line_by_carriage_return, line_list, split_terminator};
use crate::text_content::is_text;
use crate::violation::Violation;

const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";
const NEWLINE: &[u8] = b"\n";

struct Ending<'content> {
	body: &'content [u8],
	newline: &'content [u8],
	newline_count: usize,
}

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	let Some(ending) = wrong_ending(path, content) else {
		return Vec::new();
	};
	let last_line = line_list(ending.body).last().map_or(1, |line| line.number);
	if ending.newline_count == 0 {
		return vec![Violation::on_line(last_line, "missing final newline")];
	}
	let extra = ending.newline_count.saturating_sub(1);
	let noun = if extra == 1 { "line" } else { "lines" };
	vec![Violation::on_line(
		last_line.saturating_add(1),
		format!("{extra} blank {noun} at end of file"),
	)]
}

pub(crate) fn repair(path: &Path, content: &[u8]) -> Option<Vec<u8>> {
	let ending = wrong_ending(path, content)?;
	if ending.newline_count == 0 {
		let terminated = [content, usual_newline(content)].concat();
		return Some(repair(path, &terminated).unwrap_or(terminated));
	}
	Some([ending.body, ending.newline].concat())
}

fn ending(content: &[u8]) -> Ending<'_> {
	let mut ending = Ending {
		body: content,
		newline: &[],
		newline_count: 0,
	};
	loop {
		let (body, newline) = split_terminator(ending.body);
		if newline.is_empty() {
			return ending;
		}
		ending = Ending {
			body,
			newline,
			newline_count: ending.newline_count.saturating_add(1),
		};
	}
}

fn usual_newline(content: &[u8]) -> &[u8] {
	line_list(content)
		.next()
		.map(|line| line.terminator)
		.filter(|terminator| !terminator.is_empty())
		.unwrap_or(NEWLINE)
}

fn wrong_ending<'content>(path: &Path, content: &'content [u8]) -> Option<Ending<'content>> {
	let holds_nothing = content.is_empty() || content == BYTE_ORDER_MARK;
	let ending = ending(content);
	let is_wrong = !holds_nothing
		&& ending.newline_count != 1
		&& !ends_line_by_carriage_return(content)
		&& is_text(path, content);
	is_wrong.then_some(ending)
}
