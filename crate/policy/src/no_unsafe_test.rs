use crate::Policy::NoUnsafe;
use crate::test_support::{assert_accepted, assert_refused, report, unmasked};

#[test]
fn no_unsafe_refuses_the_keyword_and_the_attribute() {
	assert_refused(
		&NoUnsafe,
		"a.rs",
		&[
			"un~safe { f() }\n",
			"un~safe fn f() {}\n",
			"un~safe impl Send for A {}\n",
			"#[un~safe(link_section = \"a\")]\n",
			"#[un~safe(no_mangle, x)]\n",
			"#[un~safe (link_section = \"a\")]\n",
			"#[un~safe\n(no_mangle)]\n",
			"\u{2014}un~safe\n",
			"un~safe",
		]
		.map(unmasked),
	);
}

#[test]
fn no_unsafe_accepts_a_longer_word_and_the_exempt_attribute() {
	assert_accepted(
		&NoUnsafe,
		"a.rs",
		&[
			"#[un~safe(no_mangle)]\nfn f() {}\n",
			"#![forbid(un~safe_code)]\n",
			"let not_un~safe = 1;\n",
			"let \u{e9}un~safe = 1;\n",
			"let un~safe\u{e9} = 1;\n",
			"#[un~safe]\n",
			"",
		]
		.map(unmasked),
	);
	assert_accepted(&NoUnsafe, "a.md", &[unmasked("un~safe { f() }\n")]);
}

#[test]
fn no_unsafe_points_at_the_word() {
	assert_eq!(
		report(
			&NoUnsafe,
			"a.rs",
			unmasked("fn f() {\n\tun~safe { g() }\n}\n#[un~safe(export_name = \"a\")]\n")
		),
		["2:2: unsafe code", "4:3: unsafe attribute"]
	);
}
