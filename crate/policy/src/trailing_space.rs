use std::ops::BitOr as _;
use std::path::Path;

use crate::binary::is_binary;
use crate::file_name::has_suffix;
use crate::line::{Line, line_list};
use crate::locator::{Location, column_after};
use crate::violation::Violation;

const MARKDOWN_BREAK: &[u8] = b"  ";

struct Trimmed<'content> {
	kept: &'content [u8],
	line_break: &'static [u8],
}

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if !has_candidate(content) || is_binary(content) {
		return Vec::new();
	}
	let markdown = has_suffix(path, ".md");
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
	if !has_candidate(content) || is_binary(content) {
		return None;
	}
	let markdown = has_suffix(path, ".md");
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

fn has_candidate(content: &[u8]) -> bool {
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
