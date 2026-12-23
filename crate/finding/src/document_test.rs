use serde::Deserialize;

use crate::document::{Piece, piece_list, position};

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
