use crate::line::{Line, line_list};

#[test]
fn line_list_splits_the_terminator_from_the_body() {
	assert_eq!(
		line_list(b"a\n\r\nb\rc\r\r\nd").collect::<Vec<_>>(),
		[
			Line {
				body: b"a",
				number: 1,
				terminator: b"\n"
			},
			Line {
				body: b"",
				number: 2,
				terminator: b"\r\n"
			},
			Line {
				body: b"b\rc\r",
				number: 3,
				terminator: b"\r\n"
			},
			Line {
				body: b"d",
				number: 4,
				terminator: b""
			},
		]
	);
}

#[test]
fn line_list_has_no_line_after_the_last_newline() {
	assert_eq!(line_list(b"").count(), 0);
	assert_eq!(line_list(b"\n").count(), 1);
	assert_eq!(line_list(b"a\nb\n").count(), 2);
}
