use std::path::Path;

use crate::byte_search::{byte_position, byte_position_list};
use crate::file_name::has_suffix;
use crate::locator::Locator;
use crate::rust_code::rust_code;
use crate::violation::Violation;
use crate::word::ends_with_word;

const CONDITIONAL_ATTRIBUTE: &[u8] = b"cfg_attr";
const COVERAGE: &[u8] = b"coverage";
const COVERAGE_CONDITION_LIST: [&[u8]; 2] = [b"cfg(not", CONDITIONAL_ATTRIBUTE];
const LEVEL_LIST: [&[u8]; 2] = [b"allow", b"expect"];

struct Suppression {
	message: &'static str,
	start: usize,
}

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	if !has_suffix(path, ".rs") {
		return Vec::new();
	}
	let mut locator = Locator::new(content);
	suppression_list(&rust_code(content))
		.into_iter()
		.map(|suppression| Violation::at(locator.locate(suppression.start), suppression.message))
		.collect()
}

fn suppression_list(content: &[u8]) -> Vec<Suppression> {
	let mut suppression_list = Vec::new();
	let mut conditional = None;
	let mut passed = 0_usize;
	let mut reported_until = 0_usize;
	for parenthesis in byte_position_list(content, b'(') {
		let (before, rest) = content.split_at_checked(parenthesis).unwrap_or_default();
		conditional = conditional.filter(|_| is_same_attribute(before, passed));
		passed = parenthesis;
		if let Some(head) = before.strip_suffix(CONDITIONAL_ATTRIBUTE) {
			conditional = conditional.or(Some(head.len()));
		}
		if parenthesis < reported_until {
			continue;
		}
		if let Some(suppression) = suppression(before, rest, conditional) {
			suppression_list.push(suppression);
			reported_until = byte_position(rest, b']')
				.map_or(content.len(), |closing| parenthesis.saturating_add(closing));
		}
	}
	suppression_list
}

fn is_same_attribute(before: &[u8], start: usize) -> bool {
	!before.get(start..).unwrap_or_default().contains(&b']')
}

fn suppression(before: &[u8], rest: &[u8], conditional: Option<usize>) -> Option<Suppression> {
	coverage_start(before, rest)
		.map(|start| Suppression {
			message: "coverage exclusion",
			start,
		})
		.or_else(|| {
			Some(Suppression {
				message: "lint suppression",
				start: level_start(before.trim_ascii_end(), conditional)?,
			})
		})
}

fn coverage_start(before: &[u8], rest: &[u8]) -> Option<usize> {
	let argument = rest.strip_prefix(b"(")?;
	if argument.starts_with(COVERAGE) {
		return COVERAGE_CONDITION_LIST
			.iter()
			.find_map(|condition| before.strip_suffix(*condition))
			.map(<[u8]>::len);
	}
	argument
		.starts_with(b"off)")
		.then(|| before.strip_suffix(COVERAGE))?
		.map(<[u8]>::len)
}

fn level_start(before: &[u8], conditional: Option<usize>) -> Option<usize> {
	let head = LEVEL_LIST
		.iter()
		.find_map(|level| before.strip_suffix(*level))?;
	attribute_start(head)
		.or_else(|| conditional.filter(|start| *start < head.len() && !ends_with_word(head)))
}

fn attribute_start(head: &[u8]) -> Option<usize> {
	let opening = head.trim_ascii_end().strip_suffix(b"[")?.trim_ascii_end();
	opening
		.strip_suffix(b"!")
		.unwrap_or(opening)
		.trim_ascii_end()
		.strip_suffix(b"#")
		.map(<[u8]>::len)
}
