use crate::Policy::NoComment;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn judge_reports_one_finding_per_comment_with_its_position() {
	assert_eq!(
		report(
			&NoComment,
			"finding.rs",
			"let x = 1;\nlet y = 2; // note\n\t/* a\nb */ let z = 3;\n// c\n// d\n"
		),
		[
			"2:12: comment",
			"3:2: comment",
			"5:1: comment",
			"6:1: comment"
		]
	);
	assert_eq!(
		report(&NoComment, "finding.py", "x = 1\n\"\"\"doc\"\"\"\n"),
		["2:1: docstring"]
	);
}

#[test]
fn judge_picks_the_language_by_file_name() {
	for path in ["a.rs", "a.ts", "a.tsx", "dir/a.rs", "a.d.ts"] {
		assert_refused(&NoComment, path, &["// note\n"]);
	}
	for path in [
		"a.nix", "a.sh", "a.bash", "a.toml", "a.yml", "a.yaml", "a.py",
	] {
		assert_refused(&NoComment, path, &["# note\n"]);
	}
	for path in ["a.md", "a.rst", "rs", "a.rs/b", "a.RS", "Makefile", ""] {
		assert_accepted(&NoComment, path, &["# title\n// note\n"]);
	}
}

#[test]
fn judge_accepts_an_empty_file() {
	for path in ["a.rs", "a.tsx", "a.nix", "a.sh", "a.toml", "a.yaml", "a.py"] {
		assert_accepted(&NoComment, path, &[""]);
	}
}

#[test]
fn judge_reads_past_a_byte_order_mark() {
	for (path, content) in [
		("a.rs", "\u{feff}// note\n"),
		("a.ts", "\u{feff}// note\n"),
		("a.nix", "\u{feff}# note\n"),
		("a.sh", "\u{feff}# note\n"),
		("a.toml", "\u{feff}# note\n"),
		("a.yaml", "\u{feff}# note\n"),
		("a.py", "\u{feff}# note\n"),
	] {
		assert_eq!(
			report(&NoComment, path, content),
			["1:2: comment"],
			"{path}"
		);
	}
	assert_eq!(
		report(&NoComment, "a.py", "\u{feff}\"doc\"\n"),
		["1:2: docstring"]
	);
	assert_accepted(&NoComment, "a.yaml", &["\u{feff}a: |\n  # text\n"]);
}

#[test]
fn judge_stays_linear_on_a_literal_that_never_closes() {
	for (path, opening) in [
		("a.rs", "\\\""),
		("a.ts", "\\\""),
		("a.ts", "\\'"),
		("a.ts", "=/["),
		("a.toml", "\\\""),
		("a.bash", "<<E\n"),
		("a.bash", "$'\\'"),
		("a.bash", "$(( ) "),
	] {
		let content = format!("{hostile}\n// a\n", hostile = opening.repeat(10_000));
		assert!(
			report(&NoComment, path, content).len() <= 1,
			"{path} {opening}"
		);
	}
}
