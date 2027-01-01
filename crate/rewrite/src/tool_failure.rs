use std::iter;
use std::path::Path;
use std::sync::Arc;

use capture::Captured;
use finding::{Finding, Parser, Severity, ToolOutput, plain_text};
use verdict::{FailedUnit, Failure, Subject};

const DETAIL_LINE_LIMIT: usize = 6;

pub(crate) fn tool_failure(path: &Path, code: i32, words: &Captured) -> FailedUnit {
	let (mut finding_list, other_list): (Vec<Finding>, Vec<Finding>) = placed_list(path, words)
		.into_iter()
		.partition(|finding| finding.severity == Severity::Error);
	let is_proven = !finding_list.is_empty();
	if !is_proven {
		finding_list.push(first_words(code, words).at(path));
	}
	finding_list.extend(other_list);
	FailedUnit {
		failure: Failure {
			finding_list,
			text: failure_text(path, code, words),
			..Failure::default()
		},
		group: Arc::default(),
		is_proven,
		subject: Subject::File(path.to_path_buf()),
	}
}

pub(crate) fn word_text(words: &Captured) -> String {
	[plain_text(&words.stderr), plain_text(&words.stdout)]
		.into_iter()
		.filter(|text| !text.trim().is_empty())
		.collect::<Vec<_>>()
		.join("\n")
}

fn failure_text(path: &Path, code: i32, words: &Captured) -> String {
	let headline = format!("{path}: exit code {code}", path = path.display());
	iter::once(headline)
		.chain(Some(word_text(words)).filter(|text| !text.is_empty()))
		.collect::<Vec<_>>()
		.join("\n")
}

fn first_words(code: i32, words: &Captured) -> Finding {
	let text = word_text(words);
	let mut line_list = text.lines().filter(|line| !line.trim().is_empty());
	let Some(message) = line_list.next() else {
		return Finding::error(format!("exit code {code}"));
	};
	let detail = line_list
		.take(DETAIL_LINE_LIMIT)
		.collect::<Vec<_>>()
		.join("\n");
	let finding = Finding::error(message.trim());
	if detail.is_empty() {
		finding
	} else {
		finding.detailed(detail)
	}
}

fn placed_list(path: &Path, words: &Captured) -> Vec<Finding> {
	let parsed = Parser::Gcc.parse(ToolOutput {
		stderr: &words.stderr,
		stdout: &words.stdout,
	});
	let mut placed_list = Vec::new();
	for finding in parsed.finding_list {
		let placed = finding.at(path);
		if !placed_list.contains(&placed) {
			placed_list.push(placed);
		}
	}
	placed_list
}
