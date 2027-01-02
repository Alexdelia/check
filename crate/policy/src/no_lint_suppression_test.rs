use crate::Policy::NoLintSuppression;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn no_lint_suppression_refuses_every_form() {
	assert_refused(
		&NoLintSuppression,
		"a.rs",
		&[
			"#[allow(dead_code)]\n",
			"#[ allow(dead_code)]\n",
			"#[allow\n(dead_code)]\n",
			"#![expect(unused)]\n",
			"#[cfg_attr(test, allow(unused))]\n",
			"#[cfg_attr(\n  test,\n  allow(dead_code)\n)]\n",
			"#[cfg_attr(\n    test,\n    allow(\n        clippy::unwrap_used,\n        clippy::expect_used\n    )\n)]\nmod test;\n",
			"#[coverage(off)]\n",
			"#[cfg(not(coverage))]\n",
			"#[cfg_attr(coverage_nightly, coverage(off))]\n",
		],
	);
	let allowed = "#[allow(dead_code)]\n";
	assert_refused(&NoLintSuppression, "c d.rs", &[&allowed]);
	assert_refused(&NoLintSuppression, "-n.rs", &[&allowed]);
	assert_refused(
		&NoLintSuppression,
		"binary.rs",
		&[format!("x\0\n{allowed}")],
	);
	let not_utf8 = [b"#[cfg_attr(test,".as_slice(), b"\xff allow(unused))]\n"].concat();
	assert_refused(&NoLintSuppression, "a.rs", &[not_utf8]);
}

#[test]
fn no_lint_suppression_accepts_other_attributes_and_calls() {
	assert_accepted(
		&NoLintSuppression,
		"a.rs",
		&[
			"#[derive(Debug)]\n",
			"#[cfg_attr(test, derive(Debug))]\nstruct A;\n#[derive(Clone)]\nstruct B;\n",
			"#[cfg_attr(test, derive(Debug))]\nfn f() { x.expect(\"y\"); }\n",
			"#[cfg_attr(test, disallow(x))]\n",
			"x.expect(\"y\");\nallow(z);\n",
			"#[deny(dead_code)]\n",
			"#[allow]\n",
			"#[cfg(coverage)]\n",
			"coverage(on)\n",
		],
	);
	assert_accepted(&NoLintSuppression, "a b.rs", &["#[derive(Debug)]\n"]);
	assert_accepted(&NoLintSuppression, "-n.rs", &["#[derive(Debug)]\n"]);
	assert_accepted(&NoLintSuppression, "a.md", &["#[allow(dead_code)]\n"]);
}

#[test]
fn no_lint_suppression_points_at_the_attribute_once() {
	let content = "fn f() {}\n\t#[allow(dead_code)] #![expect(unused)]\n#[cfg_attr(\n\ta,\n\tallow(b),\n\texpect(c)\n)]\n#[cfg_attr(coverage, coverage(off))]\n#[coverage(off)]\n";
	assert_eq!(
		report(&NoLintSuppression, "a.rs", content),
		[
			"2:2: lint suppression",
			"2:22: lint suppression",
			"3:3: lint suppression",
			"8:3: coverage exclusion",
			"9:3: coverage exclusion",
		]
	);
}

#[test]
fn no_lint_suppression_reads_an_unclosed_attribute() {
	assert_eq!(
		report(&NoLintSuppression, "a.rs", "#[allow(a)\n#[allow(b)\n"),
		["1:1: lint suppression"]
	);
}

#[test]
fn no_lint_suppression_reads_an_attribute_spread_with_spaces() {
	assert_refused(
		&NoLintSuppression,
		"a.rs",
		&[
			"# [allow(dead_code)]\n",
			"# ! [allow(dead_code)]\n",
			"#\n[\nallow (dead_code)]\n",
		],
	);
}

#[test]
fn no_lint_suppression_stays_linear_on_an_unclosed_attribute() {
	let content = "cfg_attr(".repeat(200_000);
	assert_accepted(&NoLintSuppression, "a.rs", &[content]);
}

#[test]
fn no_lint_suppression_leaves_text_and_comments_alone() {
	assert_accepted(
		&NoLintSuppression,
		"a.rs",
		&[
			"const A: &str = \"#[allow(dead_code)]\";\n",
			"const A: &str = r#\"\n#![allow(dead_code)]\n\"#;\n",
			"// #[allow(dead_code)]\n",
			"/* /* */ #[allow(dead_code)] */\n",
			"/// ```\n/// #![allow(dead_code)]\n/// ```\nfn f() {}\n",
			"#[doc = \"#[allow(dead_code)]\"]\nfn f() {}\n",
			"#[cfg_attr(test, doc = \"allow(x)\")]\nfn f() {}\n",
		],
	);
	assert_eq!(
		report(
			&NoLintSuppression,
			"a.rs",
			"const A: &str = \"\u{e9}]\"; // '\"'\n#[/* a */ allow(dead_code)]\n"
		),
		["2:1: lint suppression"]
	);
}
