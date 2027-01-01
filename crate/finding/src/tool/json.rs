use serde::de::DeserializeOwned;

use crate::Parsed;
use crate::document::{Piece, piece_list};
use crate::report::Report;
use crate::tool::Output;

pub(crate) fn parse<D, R>(output: Output<'_>, mut read: R) -> Parsed
where
	D: DeserializeOwned,
	R: FnMut(&mut Report, D),
{
	let mut report = Report::default();
	for piece in piece_list(output.stdout) {
		match piece {
			Piece::Document(document) => read(&mut report, document),
			Piece::Line(line) => report.report_line(line),
			Piece::Unread => report.refuse_unread(),
		}
	}
	for piece in piece_list(output.stderr) {
		match piece {
			Piece::Document(document) => read(&mut report, document),
			Piece::Line(line) => report.line(line),
			Piece::Unread => report.refuse_unread(),
		}
	}
	report.finish()
}
