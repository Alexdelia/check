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
