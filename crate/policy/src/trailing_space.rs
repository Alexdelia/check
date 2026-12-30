use std::ops::BitOr as _;
use std::path::Path;

use crate::line::{Line, ends_line_by_carriage_return, line_list};
use crate::locator::{Location, column_after};
use crate::text_content::is_text;
use crate::violation::Violation;

const MARKDOWN_BREAK: &[u8] = b"  ";
const MARKDOWN_EXTENSION_LIST: [&str; 7] = ["markdown", "md", "mdown", "mdx", "mkd", "qmd", "rmd"];

struct Trimmed<'content> {
	kept: &'content [u8],
	line_break: &'static [u8],
}

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if !is_candidate(path, content) {
		return Vec::new();
	}
	let markdown = is_markdown(path);
	line_list(content)
		.filter_map(|line| {
			let trimmed = trim(&line, markdown)?;
			let location = Location {
				column: column_after(trimmed.kept),
				line: line.number,
			};
			Some(Violation::at(location, "trailing space"))
		})
		.collect()
}

pub(crate) fn repair(path: &Path, content: &[u8]) -> Option<Vec<u8>> {
	if !is_candidate(path, content) {
		return None;
	}
	let markdown = is_markdown(path);
	let mut changed = false;
	let mut repaired = Vec::with_capacity(content.len());
	for line in line_list(content) {
		if let Some(trimmed) = trim(&line, markdown) {
			changed = true;
			repaired.extend_from_slice(trimmed.kept);
			repaired.extend_from_slice(trimmed.line_break);
		} else {
			repaired.extend_from_slice(line.body);
		}
		repaired.extend_from_slice(line.terminator);
	}
	changed.then_some(repaired)
}

fn has_spaced_line_end(content: &[u8]) -> bool {
	let spaced_line_end = content
		.iter()
		.zip(content.iter().skip(1))
		.map(|(byte, next)| {
			let ends_line = u8::from(*next == b'\n') | u8::from(*next == b'\r');
			ends_line & (u8::from(*byte == b' ') | u8::from(*byte == b'\t'))
		})
		.fold(0, u8::bitor);
	spaced_line_end != 0
		|| content
			.last()
			.is_some_and(|byte| matches!(byte, b' ' | b'\t'))
}

fn is_candidate(path: &Path, content: &[u8]) -> bool {
	has_spaced_line_end(content) && !ends_line_by_carriage_return(content) && is_text(path, content)
}

fn is_markdown(path: &Path) -> bool {
	path.extension().is_some_and(|extension| {
		MARKDOWN_EXTENSION_LIST
			.into_iter()
			.any(|known| extension.eq_ignore_ascii_case(known))
	})
}

fn trim<'content>(line: &Line<'content>, markdown: bool) -> Option<Trimmed<'content>> {
	let kept_len = line
		.body
		.iter()
		.rposition(|byte| !matches!(byte, b' ' | b'\t' | b'\r'))
		.map_or(0, |last| last.saturating_add(1));
	let (kept, trailing) = line.body.split_at_checked(kept_len)?;
	let refused = trailing.contains(&b' ') || trailing.contains(&b'\t');
	if !refused || (markdown && trailing == MARKDOWN_BREAK) {
		return None;
	}
	let breaks = markdown && !kept.is_empty() && trailing.ends_with(MARKDOWN_BREAK);
	Some(Trimmed {
		kept,
		line_break: if breaks { MARKDOWN_BREAK } else { &[] },
	})
}
