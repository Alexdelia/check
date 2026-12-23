use std::path::Path;

use super::comment::{Comment, CommentKind};
use super::exemption::{Verdict, verdict};
use super::language::Language;
use crate::locator::Locator;
use crate::violation::Violation;

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	let Some(language) = Language::of(path) else {
		return Vec::new();
	};
	let mut locator = Locator::new(content);
	let mut previous_end = None;
	let mut violation_list = Vec::new();
	for comment in language.comment_list(content) {
		let second = previous_end.is_some_and(|end| shares_line(content, end, comment.start));
		if let Some((offset, message)) = refusal(content, comment, language, second) {
			violation_list.push(Violation::at(locator.locate(offset), message));
		}
		previous_end = Some(comment.end);
	}
	violation_list
}

fn shares_line(content: &[u8], previous_end: usize, start: usize) -> bool {
	!content
		.get(previous_end..start)
		.unwrap_or_default()
		.contains(&b'\n')
}

fn refusal(
	content: &[u8],
	comment: Comment,
	language: Language,
	second: bool,
) -> Option<(usize, &'static str)> {
	if comment.kind == CommentKind::Docstring {
		return Some((comment.start, "docstring"));
	}
	if second {
		return Some((comment.start, "comment"));
	}
	match verdict(content, comment, language) {
		Verdict::Exempt => None,
		Verdict::Refused => Some((comment.start, "comment")),
		Verdict::SecondComment { offset } => Some((offset, "second comment after a TODO")),
	}
}
