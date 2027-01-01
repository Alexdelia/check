use serde_json::from_str;

use crate::document::{Piece, piece_list};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::tool::json_draft::{Draft, Place};
use crate::tool::json_walk::Walked;
use crate::{Finding, Parsed};

const NO_PLACE: &str = "its JSON report has no place check knows";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Understanding {
	Finding,
	Nothing,
	Unclear,
}

#[derive(Default)]
struct Reader {
	has_finding: bool,
	is_unclear: bool,
	report: Report,
}

impl Reader {
	fn finish(mut self) -> Parsed {
		if self.is_unclear && !self.has_finding {
			self.report.refuse(NO_PLACE);
		}
		self.report.finish()
	}

	fn read(&mut self, walked: Walked) {
		self.is_unclear |= walked.is_unclear;
		for draft in walked.draft_list {
			match placed(draft) {
				Some(finding) => {
					self.has_finding = true;
					self.report.add(finding);
				}
				None => self.is_unclear = true,
			}
		}
	}

	fn read_line(&mut self, line: &str) {
		self.report.refuse_broken(line);
		let Some(start) = document_start(line) else {
			return;
		};
		match line.get(start..).map(from_str::<Walked>) {
			Some(Ok(walked)) => self.read(walked),
			_ => self.is_unclear = true,
		}
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	read(output).finish()
}

pub(crate) fn understanding(document: &str) -> Understanding {
	let reader = read(Output {
		stderr: "",
		stdout: document,
	});
	if reader.is_unclear {
		Understanding::Unclear
	} else if reader.has_finding {
		Understanding::Finding
	} else {
		Understanding::Nothing
	}
}

fn document_start(line: &str) -> Option<usize> {
	["{\"", "[{"]
		.iter()
		.filter_map(|start| line.find(start))
		.min()
		.or_else(|| line.trim_end().strip_suffix('{').map(str::len))
}

fn placed(draft: Draft) -> Option<Finding> {
	let is_bare = draft.is_bare();
	let path = draft
		.place_list
		.iter()
		.find(|place| place.is_named)
		.or_else(|| {
			draft
				.place_list
				.iter()
				.find(|place| Place::is_path_like(place))
		})
		.and_then(|place| source_path(&place.text));
	if path.is_none() && is_bare {
		return None;
	}
	Some(Finding {
		path,
		..draft.finding
	})
}

fn read(output: Output<'_>) -> Reader {
	let mut reader = Reader::default();
	for text in [output.stdout, output.stderr] {
		for piece in piece_list::<Walked>(text) {
			match piece {
				Piece::Document(walked) => reader.read(walked),
				Piece::Line(line) => reader.read_line(line),
				Piece::Unread => reader.report.refuse_unread(),
			}
		}
	}
	reader
}
