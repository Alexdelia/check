use crate::Policy::Sorted;
use crate::test_support::{assert_accepted, repaired, report};

fn fixed(path: &str, content: &str) -> String {
	let Some(found) = repaired(&Sorted, path, content) else {
		panic!("nothing to repair in {content}");
	};
	assert_ne!(report(&Sorted, path, content), [""; 0], "{content}");
	found.replace("\\n", "\n").replace("\\\\", "\\")
}

#[test]
fn sorted_lines_pass() {
	assert_accepted(
		&Sorted,
		"a.txt",
		&[
			"",
			"a",
			"a\nb\n",
			"a\na\n",
			"B\na\n",
			"b\n\na\n",
			"- b\n- c\n",
		],
	);
	assert_accepted(
		&Sorted,
		"requirements.txt",
		&[
			"a\nB\nc\n",
			"b\n-r base.txt\na\n",
			"b==1\nb-c==1\n",
			"Django>=4\ndjango-filter\n",
		],
	);
}

#[test]
fn the_first_wrong_line_of_a_block_is_told() {
	assert_eq!(
		report(&Sorted, "a.txt", "b\na\n\nd\ne\nc\n"),
		[
			"2: not sorted: it belongs above line 1",
			"6: not sorted: it belongs above line 5"
		]
	);
}

#[test]
fn lines_are_sorted_between_empty_ones() {
	assert_eq!(fixed("a.txt", "b\na\n\nd\nc\n"), "a\nb\n\nc\nd\n");
	assert_eq!(fixed("a.txt", "- b\n- a\n"), "- a\n- b\n");
}

#[test]
fn a_last_line_without_an_end_gets_one_and_the_new_last_line_loses_it() {
	assert_eq!(fixed("a.txt", "b\na"), "a\nb");
	assert_eq!(
		repaired(&Sorted, "a.txt", "b\r\na"),
		Some("a\\r\\nb".to_owned())
	);
}

#[test]
fn a_requirement_keeps_its_hash_lines_and_its_comments() {
	assert_eq!(
		fixed(
			"requirements/dev.txt",
			"# top\nb==1 \\\n    --hash=sha256:2 \\\n    --hash=sha256:1\n    # via c\na==1\n    # via b\n# end\n"
		),
		"a==1\n    # via b\n# top\nb==1 \\\n    --hash=sha256:2 \\\n    --hash=sha256:1\n    # via c\n# end\n"
	);
}

#[test]
fn an_option_stays_and_ends_a_block() {
	assert_eq!(
		fixed(
			"requirements.txt",
			"--index-url https://a\nc\nb\n-r a.txt\na\n"
		),
		"--index-url https://a\nb\nc\n-r a.txt\na\n"
	);
	assert_accepted(
		&Sorted,
		"requirements.txt",
		&["b\n--find-links \\\n  a\nc\na~=1\n".replace("c\na", "a\nc")],
	);
}

#[test]
fn an_address_is_sorted_by_the_package_it_names() {
	assert_accepted(
		&Sorted,
		"constraints.txt",
		&["a\ngit+https://x.y/z#egg=b\nc\n"],
	);
}

#[test]
fn a_comment_at_the_top_of_a_list_stays_there() {
	assert_eq!(
		fixed("a.list", "# keep sorted\nzebra\n# sour\napple\n"),
		"# keep sorted\n# sour\napple\nzebra\n"
	);
	assert_eq!(fixed("a.list", "\n# top\nb\na\n"), "\n# top\na\nb\n");
	assert_eq!(
		fixed("requirements.txt", "# why b\nb\na\n"),
		"a\n# why b\nb\n"
	);
}

#[test]
fn a_byte_order_mark_is_part_of_no_line() {
	for path in ["a.txt", "requirements.txt"] {
		assert_accepted(&Sorted, path, &["\u{feff}a\nb\n"]);
		assert_eq!(
			repaired(&Sorted, path, "\u{feff}b\na\n"),
			Some("\\xef\\xbb\\xbfa\\nb\\n".to_owned())
		);
	}
}

#[test]
fn a_last_line_that_goes_on_is_told_and_moves_nothing() {
	for (path, content) in [
		("a.txt", "b\na \\"),
		("a.txt", "b\na \\\n"),
		("requirements.txt", "b\na\n\n-r \\\n"),
	] {
		assert_eq!(
			report(&Sorted, path, content),
			["2: not sorted: it belongs above line 1, by hand: the last line ends with `\\`"]
		);
		assert_eq!(repaired(&Sorted, path, content), None, "{content}");
	}
	assert_accepted(&Sorted, "a.txt", &["A\n\\"]);
}

#[test]
fn a_repair_of_what_is_sorted_writes_nothing() {
	assert_eq!(repaired(&Sorted, "a.txt", "a\n\n\nb"), None);
}
