use std::path::Path;

use crate::FileState;
use crate::Policy::TrailingSpace;
use crate::test_support::{assert_accepted, report};

fn repaired(path: &str, content: &str) -> Option<String> {
	TrailingSpace
		.repair(Path::new(path), content.as_bytes(), &FileState::default())
		.map(|clean| String::from_utf8(clean).unwrap())
}

#[test]
fn trailing_space_points_at_the_first_one_of_each_line() {
	assert_eq!(
		report(&TrailingSpace, "a.rs", "a \nb\n\u{e9}\t \r\n  \nc "),
		[
			"1:2: trailing space",
			"3:2: trailing space",
			"4:1: trailing space",
			"5:2: trailing space"
		]
	);
}

#[test]
fn trailing_space_removes_it_and_keeps_the_line_ending() {
	assert_eq!(
		repaired("a.rs", "a \nb\n c\t \r\n  \nd ").unwrap(),
		"a\nb\n c\r\n\nd"
	);
	assert_eq!(repaired("a.rs", "a \r \n").unwrap(), "a\n");
	assert_eq!(repaired("a.rs", "a \r\r\n").unwrap(), "a\r\n");
	assert_eq!(repaired("a.rs", "\u{feff}a \n").unwrap(), "\u{feff}a\n");
	assert_eq!(repaired("a", "no line end ").unwrap(), "no line end");
}

#[test]
fn trailing_space_accepts_a_clean_or_binary_content() {
	for content in ["", "a\n", " a b\n\n", "a\r\n", "a\r\r\n", "a"] {
		assert_accepted(&TrailingSpace, "a.rs", &[content]);
		assert_eq!(repaired("a.rs", content), None);
	}
	assert_accepted(&TrailingSpace, "a.png", &["\0 \n"]);
	assert_eq!(repaired("a.png", "\0 \n"), None);
}

#[test]
fn trailing_space_leaves_alone_what_is_not_text() {
	let late_nul = [vec![b'a'; 9000], b" \n\0".to_vec()].concat();
	for (name, content) in [
		("a", late_nul.as_slice()),
		("a", b"caf\xe9 \n"),
		("a", b"\xfe\xff\0a\0 \n\0"),
		("a", b"\n\x05he \nlo"),
		("a", b"%PDF-1.4 \n"),
		("a", b"a \rb \r"),
		("a.sig", b"words \n"),
	] {
		let path = Path::new(name);
		assert_eq!(
			TrailingSpace.judge(path, content, &FileState::default()),
			[],
			"{content:?}"
		);
		assert_eq!(
			TrailingSpace.repair(path, content, &FileState::default()),
			None,
			"{content:?}"
		);
	}
}

#[test]
fn trailing_space_keeps_a_markdown_line_break() {
	assert_accepted(&TrailingSpace, "a.md", &["a  \nb\n", "a  \r\nb\n"]);
	for name in ["a.md", "README.MD", "a.markdown", "a.mdx", "a.Rmd"] {
		assert_eq!(repaired(name, "a  \nb\n"), None, "{name}");
	}
	assert_eq!(repaired("a.rs", "a  \nb\n").unwrap(), "a\nb\n");
	assert_eq!(
		report(&TrailingSpace, "a.md", "a \nb   \nc\t\n"),
		[
			"1:2: trailing space",
			"2:2: trailing space",
			"3:2: trailing space"
		]
	);
}

#[test]
fn trailing_space_repair_keeps_the_markdown_rendering() {
	assert_eq!(
		repaired("a.md", "a \nb    \nc\t\nd\t  \n   \n").unwrap(),
		"a\nb  \nc\nd  \n\n"
	);
}
