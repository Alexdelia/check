use crate::binary::is_binary;
use crate::line::{line_list, split_terminator};
use crate::violation::Violation;

const NEWLINE: &[u8] = b"\n";

struct Ending<'content> {
	body: &'content [u8],
	newline: &'content [u8],
	newline_count: usize,
}

pub(crate) fn judge(content: &[u8]) -> Vec<Violation> {
	if content.is_empty() || is_binary(content) {
		return Vec::new();
	}
	let ending = ending(content);
	let last_line = || line_list(ending.body).last().map_or(1, |line| line.number);
	match ending.newline_count {
		0 => vec![Violation::on_line(last_line(), "missing final newline")],
		1 => Vec::new(),
		count => {
			let extra = count.saturating_sub(1);
			let noun = if extra == 1 { "line" } else { "lines" };
			vec![Violation::on_line(
				last_line().saturating_add(1),
				format!("{extra} blank {noun} at end of file"),
			)]
		}
	}
}

pub(crate) fn repair(content: &[u8]) -> Option<Vec<u8>> {
	if content.is_empty() || is_binary(content) {
		return None;
	}
	let ending = ending(content);
	match ending.newline_count {
		0 => {
			let terminated = [content, usual_newline(content)].concat();
			Some(repair(&terminated).unwrap_or(terminated))
		}
		1 => None,
		_ => Some([ending.body, ending.newline].concat()),
	}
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
