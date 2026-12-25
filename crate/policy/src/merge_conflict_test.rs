use crate::Policy::MergeConflict;
use crate::test_support::{assert_accepted, assert_refused, report};

const MESSAGE: &str = "merge conflict marker";

#[test]
fn merge_conflict_reports_every_marker_line() {
	let content = "a\n<<<<<<< HEAD\nb\n||||||| base\nc\n=======\nd\n>>>>>>> other\n";
	for path in ["a.rs", "a.md"] {
		assert_eq!(
			report(&MergeConflict, path, content),
			["2", "4", "6", "8"].map(|line| format!("{line}: {MESSAGE}")),
			"{path}"
		);
	}
	assert_eq!(
		report(&MergeConflict, "a.rs", content.replace('\n', "\r\n")).len(),
		4
	);
}

#[test]
fn merge_conflict_refuses_a_marker_left_alone() {
	assert_refused(
		&MergeConflict,
		"a.rs",
		&["<<<<<<< HEAD\n", ">>>>>>> other\n", "||||||| base\n"],
	);
	assert_refused(
		&MergeConflict,
		"a.md",
		&[
			"<<<<<<< HEAD\n",
			"||||||| base\n",
			"=======\nb\n>>>>>>> other\n",
		],
	);
}

#[test]
fn merge_conflict_accepts_a_separator_outside_a_conflict() {
	assert_accepted(
		&MergeConflict,
		"a.md",
		&["Title\n=======\n\ntext\n", "Title\n========\n"],
	);
	assert_eq!(
		report(
			&MergeConflict,
			"a.md",
			"Title\n=======\n<<<<<<< HEAD\n>>>>>>> b\nTitle\n=======\n"
		),
		["3: merge conflict marker", "4: merge conflict marker"]
	);
	assert_eq!(
		report(&MergeConflict, "a.md", "<<<<<<< HEAD\n=======\n"),
		["1: merge conflict marker"]
	);
}

#[test]
fn merge_conflict_accepts_quoted_text() {
	assert_accepted(
		&MergeConflict,
		"a.md",
		&[
			">>>>>>> deep quote\n",
			"> <<<<<<< HEAD\n> =======\n> >>>>>>> b\n",
			"    <<<<<<< HEAD\n",
			"`<<<<<<< HEAD`\n",
		],
	);
	assert_accepted(
		&MergeConflict,
		"a.rs",
		&[
			"\t<<<<<<< HEAD\n",
			"<<<<<<<HEAD\n",
			"<<<<<<<< HEAD\n",
			"<<<<<< HEAD\n",
			"",
			"<",
		],
	);
}
