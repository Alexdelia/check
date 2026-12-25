use crate::{Code, FileAccess, Walk};

fn access(text: &str) -> FileAccess {
	Code::of(text).file_access()
}

#[test]
fn name_that_is_no_plain_literal_is_opaque() {
	for text in [
		"fs::read_to_string(path)",
		"fs::read(format!(\"doc/{name}\"))",
		"fs::read_to_string(Path::new(\"doc\").join(name))",
		"File::open(&path)",
		"path.exists()",
		"path.is_file()",
		"Command::new(\"ls\")",
		"OpenOptions::new()",
		"File::options()",
		"fs::read(\"../doc/x\")",
		"use std::fs::read; read(path)",
		"use std::fs::*; read(path)",
		"use std::fs as files; files::read(path)",
		"use std::fs::File as Opened; Opened::open(path)",
	] {
		assert!(access(text).is_opaque, "{text}");
		assert!(access(text).any(), "{text}");
	}
}

#[test]
fn plain_literal_inside_the_package_is_known() {
	for text in [
		"fs::read_to_string(\"doc/guide.md\")",
		"fs::read(\"a\")",
		"File::open(\"a\")",
		"std::fs::read(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/a\"))",
	] {
		assert_eq!(
			access(text),
			FileAccess {
				is_plain: true,
				..FileAccess::default()
			},
			"{text}"
		);
	}
}

#[test]
fn walk_is_told_apart() {
	assert_eq!(access("fs::read_dir(\"doc\")").walk, Walk::Known);
	assert_eq!(access("walkdir::WalkDir::new(x)").walk, Walk::Unknown);
	assert_eq!(access("fs::read(x)").walk, Walk::Absent);
}

#[test]
fn code_that_reads_nothing_has_no_access() {
	for text in [
		"use std::fs; use std::fs::File; use walkdir::WalkDir;",
		"fs::write(path, text); fs::create_dir_all(path)",
		"let file = 1; copy(a, b)",
	] {
		assert!(!access(text).any(), "{text}");
	}
}
