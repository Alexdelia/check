use std::sync::LazyLock;

use crate::guess::anchor::Anchor;
use crate::guess::block::{Block, Frame};
use crate::guess::file_search::hit_iter;
use crate::guess::line_message::has_letter;
use crate::guess::page::{Page, indent};
use crate::guess::resolver::Resolver;
use crate::matcher::Matcher;

const FRAME_START_LIST: &[&str] = &["File \"", "at ", "from ", "#"];
const PYTHON_START: &str = "File \"";
const REPEATED: &str = "[Previous line repeated";
const RUST_START: &str = "stack backtrace:";
const TITLE_DISTANCE: usize = 3;

static FRAME: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r#"^(?:File "[^"]+", line [0-9]+|(?:at|from) .*:[0-9]+|#[0-9]+\s.*:[0-9]+)"#)
});
static NAMED_FRAME: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^\s*[0-9]+: \S"));
static TITLE: LazyLock<Matcher> = LazyLock::new(|| Matcher::new(r"^(?:ERROR|FAIL): \S"));

pub(crate) fn trace<'run, 'text>(
	page: &Page<'text>,
	resolver: &Resolver<'run>,
	start: usize,
	has_finding: bool,
) -> Option<Block<'run, 'text>> {
	let first = page.line(start);
	let is_rust = first.trim().eq_ignore_ascii_case(RUST_START);
	if !is_rust && !is_frame(first) {
		return None;
	}
	let mut frame_list: Vec<Frame<'run>> = frame(resolver, first).into_iter().collect();
	let mut end = start.saturating_add(1);
	while end < page.len() && belongs(page.line(end), indent(first)) {
		let line = page.line(end);
		frame_list.extend(is_frame(line).then(|| frame(resolver, line)).flatten());
		end = end.saturating_add(1);
	}
	page.mark_all(start..end);
	if is_rust && has_finding {
		return Some(Block::silent(end));
	}
	Some(if first.trim_start().starts_with(PYTHON_START) {
		frame_list.reverse();
		python(page, start, end, &frame_list)
	} else {
		let above = page.above(start).or_else(|| page.previous_message(start));
		let message = above
			.filter(|_| !frame_list.is_empty())
			.map_or("", |position| page.mark(position));
		Block::told(end, &frame_list, message, &[])
	})
}

fn belongs(line: &str, limit: usize) -> bool {
	!line.trim().is_empty()
		&& (indent(line) > limit
			|| is_frame(line)
			|| NAMED_FRAME.fits(line)
			|| line.trim_start().starts_with(REPEATED))
}

pub(crate) fn frame<'run>(resolver: &Resolver<'run>, line: &str) -> Option<Frame<'run>> {
	hit_iter(resolver, line).find_map(|hit| {
		let rest = line.get(hit.end..)?;
		Some(Frame {
			anchor: Anchor::behind(rest).or_else(|| Anchor::line_word(rest))?,
			known: hit.known,
		})
	})
}

fn is_frame(line: &str) -> bool {
	let text = line.trim_start();
	FRAME_START_LIST.iter().any(|start| text.starts_with(start)) && FRAME.fits(text)
}

fn python<'run, 'text>(
	page: &Page<'text>,
	start: usize,
	end: usize,
	frame_list: &[Frame<'run>],
) -> Block<'run, 'text> {
	if frame_list.is_empty() {
		return Block::silent(end);
	}
	let title = (start.saturating_sub(TITLE_DISTANCE.saturating_add(1))..start)
		.find(|position| TITLE.fits(page.line(*position)))
		.map(|position| page.mark(position));
	let message = page.line(end);
	if !has_letter(message) || message.trim_end().ends_with(':') {
		return Block::told(end, frame_list, "", &Vec::from_iter(title));
	}
	let deeper: Vec<&str> = page
		.below(end)
		.take_while(|below| indent(page.line(*below)) > indent(message))
		.map(|below| page.mark(below).trim())
		.collect();
	let detail_list: Vec<&str> = title.into_iter().chain(deeper).collect();
	Block::told(
		end.saturating_add(1),
		frame_list,
		page.mark(end),
		&detail_list,
	)
}
