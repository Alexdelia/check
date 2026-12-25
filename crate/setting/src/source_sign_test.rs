use std::path::Path;

use crate::source_sign::SourceSign;

const TEXT: &str = "/// ```\n/// a();\n/// ```\ninclude_str!($path);";

#[test]
fn code_shows_its_example_and_hides_what_it_includes() {
	for path in ["a/src/lib.rs", "a/src/examples/mod.rs", "a/tests/x.rs"] {
		assert_eq!(
			SourceSign::of(Path::new(path), TEXT.as_bytes()),
			SourceSign {
				hides_inclusion: true,
				holds_example: true,
			},
			"{path}"
		);
	}
}

#[test]
fn manifest_is_no_code() {
	let found = SourceSign::of(Path::new("a/Cargo.toml"), TEXT.as_bytes());
	assert_eq!(found, SourceSign::default());
}
