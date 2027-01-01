use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::document::{Piece, Span, piece_list, position, span_iter};

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Item {
	id: u8,
	#[serde(default, deserialize_with = "position")]
	line: Option<u32>,
}

const fn item(id: u8) -> Item {
	Item { id, line: None }
}

#[test]
fn document_and_line_come_in_order() {
	let text = "start\n{\"id\":1}\n{\n  \"id\": 2\n} tail\n\n  {\"id\":3}{\"id\":4}\nend";
	assert_eq!(
		piece_list::<Item>(text),
		[
			Piece::Line("start"),
			Piece::Document(item(1)),
			Piece::Document(item(2)),
			Piece::Line("tail"),
			Piece::Line(""),
			Piece::Document(item(3)),
			Piece::Document(item(4)),
			Piece::Line("end"),
		]
	);
}

#[test]
fn truncated_and_foreign_document_are_lines() {
	assert_eq!(
		piece_list::<Item>("{\"name\":1}\n{\"id\":\n1"),
		[
			Piece::Line("{\"name\":1}"),
			Piece::Line("{\"id\":"),
			Piece::Line("1"),
		]
	);
}

#[test]
fn position_out_of_range_is_unknown() {
	for (line, expected) in [
		("7", Some(7)),
		("0", None),
		("-1", None),
		("99999999999", None),
		("null", None),
	] {
		let text = format!("{{\"id\":1,\"line\":{line}}}");
		assert_eq!(
			piece_list::<Item>(&text),
			[Piece::Document(Item {
				id: 1,
				line: expected
			})],
			"{line}"
		);
	}
}

#[test]
fn lines_that_stay_open_are_read_no_further_than_their_length() {
	let line = format!("{{\"a\":[\"{long}\",\n", long = "x".repeat(20_000));
	let text = line.repeat(300);
	let piece_list = piece_list::<IgnoredAny>(&text);
	assert_eq!(piece_list.last(), Some(&Piece::Unread));
	assert!(piece_list.len() < 20, "{count}", count = piece_list.len());
	let span_list: Vec<Span<'_>> = span_iter(&text).collect();
	assert_eq!(span_list, [Span::Text(&text)]);
}

#[test]
fn text_between_documents_is_one_span() {
	let span_list: Vec<Span<'_>> = span_iter("a\nb\n{\"id\":1}\n[x]\n[1]\n").collect();
	assert_eq!(
		span_list,
		[
			Span::Text("a\nb\n"),
			Span::Document("{\"id\":1}"),
			Span::Text("[x]\n[1]\n"),
		]
	);
}
