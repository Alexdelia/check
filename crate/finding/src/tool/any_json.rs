use std::path::Path;

use crate::document::{Piece, piece_list};
use crate::report::Report;
use crate::source_path::source_path;
use crate::tool::Output;
use crate::tool::json_fact::Draft;
use crate::tool::json_walk::Walked;
use crate::{Finding, Parsed};

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	for text in [output.stdout, output.stderr] {
		for piece in piece_list::<Walked>(text) {
			match piece {
				Piece::Document(walked) => {
					walked
						.draft_list
						.into_iter()
						.filter_map(placed)
						.for_each(|finding| report.add(finding));
				}
				Piece::Line(line) => report.refuse_broken(line),
				Piece::Unread => report.refuse_unread(),
			}
		}
	}
	report.finish()
}

fn is_path_like(text: &str) -> bool {
	let has_extension = Path::new(text)
		.extension()
		.is_some_and(|extension| !extension.is_empty());
	!text.contains("://") && (text.contains('/') || has_extension)
}

fn placed(draft: Draft) -> Option<Finding> {
	let path = draft
		.place_list
		.iter()
		.find(|place| place.is_named)
		.or_else(|| {
			draft
				.place_list
				.iter()
				.find(|place| is_path_like(&place.text))
		})
		.and_then(|place| source_path(&place.text))?;
	Some(draft.finding.at(path))
}
