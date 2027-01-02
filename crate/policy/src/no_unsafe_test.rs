use crate::Policy::NoUnsafe;
use crate::test_support::{assert_accepted, assert_refused, report};

#[test]
fn no_unsafe_refuses_the_keyword_and_the_attribute() {
	assert_refused(
		&NoUnsafe,
		"a.rs",
		&[
			"unsafe { f() }\n",
			"unsafe fn f() {}\n",
			"unsafe impl Send for A {}\n",
			"#[unsafe(link_section = \"a\")]\n",
			"#[unsafe(no_mangle, x)]\n",
			"#[unsafe (link_section = \"a\")]\n",
			"#[unsafe\n(no_mangle)]\n",
			"\u{2014}unsafe\n",
			"unsafe",
		],
	);
}

#[test]
fn no_unsafe_accepts_a_longer_word_and_the_exempt_attribute() {
	assert_accepted(
		&NoUnsafe,
		"a.rs",
		&[
			"#[unsafe(no_mangle)]\nfn f() {}\n",
			"#![forbid(unsafe_code)]\n",
			"let not_unsafe = 1;\n",
			"let \u{e9}unsafe = 1;\n",
			"let unsafe\u{e9} = 1;\n",
			"#[unsafe]\n",
			"",
		],
	);
	assert_accepted(&NoUnsafe, "a.md", &["unsafe { f() }\n"]);
}

#[test]
fn no_unsafe_points_at_the_word() {
	assert_eq!(
		report(
			&NoUnsafe,
			"a.rs",
			"fn f() {\n\tunsafe { g() }\n}\n#[unsafe(export_name = \"a\")]\n"
		),
		["2:2: unsafe code", "4:3: unsafe attribute"]
	);
}

#[test]
fn no_unsafe_leaves_text_and_comments_alone() {
	assert_accepted(
		&NoUnsafe,
		"a.rs",
		&["// unsafe\n", "const A: &str = \"unsafe {}\";\n"],
	);
	assert_eq!(
		report(&NoUnsafe, "a.rs", "/* unsafe */ unsafe { f(\"unsafe\") }\n"),
		["1:14: unsafe code"]
	);
}
