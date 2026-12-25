use std::path::Path;

use crate::source_sign::SourceSign;

fn sign(text: &str) -> SourceSign {
	SourceSign::of(Path::new("a/src/lib.rs"), text.as_bytes())
}

#[test]
fn access_without_a_plain_name_is_hidden_wherever_the_library_holds_it() {
	for text in [
		"fs::read_to_string(path)",
		"fs::read_dir(\"doc\")",
		"fs::read_to_string(format!(\"../{name}.md\"))",
		"Path::new(\"..\")",
		"env::var(\"DOC\")",
		"env::var(name)",
		"/// ```\n/// std::fs::read_dir(\"../doc\");\n/// ```",
		"include_str!($path)",
		"#![doc = include_str!(\"../README.md\")]",
	] {
		assert!(sign(text).hides_access, "{text}");
	}
	for text in [
		"fs::read_to_string(\"data/a.txt\")",
		"env!(\"CARGO_PKG_NAME\")",
		"/// ```\n/// assert_eq!(1, 1);\n/// ```",
		"/// reads path.parent()",
	] {
		assert!(!sign(text).hides_access, "{text}");
	}
}

#[test]
fn example_is_told_apart_from_other_code() {
	assert!(sign("/// ```\n/// a();\n/// ```").holds_example);
	assert!(!sign("/// a\nfn a() {}").holds_example);
}

#[test]
fn file_of_a_test_has_no_example_but_may_include() {
	let text = "/// ```\n/// a();\n/// ```\ninclude_str!($path); path.parent();";
	let found = SourceSign::of(Path::new("a/tests/x.rs"), text.as_bytes());
	assert_eq!(
		found,
		SourceSign {
			hides_inclusion: true,
			..SourceSign::default()
		}
	);
}

#[test]
fn manifest_is_no_code() {
	let found = SourceSign::of(Path::new("a/Cargo.toml"), b"include_str!($x) parent");
	assert_eq!(found, SourceSign::default());
}
