use crate::Code;

fn assert_leaves(text_list: &[&str], leaves: bool) {
	for text in text_list {
		assert_eq!(Code::of(text).leaves(), leaves, "{text}");
	}
}

#[test]
fn every_spelling_of_a_way_out_is_a_sign() {
	assert_leaves(
		&[
			"read_dir(format!(\"{}/../doc\", env!(\"CARGO_MANIFEST_DIR\")))",
			"format!(\"{root}/../doc\")",
			"Path::new(\"../doc/guide\").with_extension(\"md\")",
			"concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../doc\")",
			"concat!(\".\", \"./doc\")",
			"String::from(\".\") + \"./doc\"",
			"\".\".repeat(2)",
			"\"\\x2e\\x2e/doc\"",
			"\"\\u{2e}\\u{2e}/doc\"",
			"r#\"../doc\"#",
			"b\"../doc\"",
			"Path::new(\"..\")",
			"Path::new(\"/home\")",
			"root.parent()",
			"Path::parent",
			"Component::ParentDir",
			"path.ancestors()",
			"path.pop()",
			"workspace_root()",
			"text[\"workspace_root\"]",
			"[\"metadata\", \"--no-deps\"]",
			"fs::metadata(path)",
			"env::current_exe()",
			"[\"grep\", \"--\", \":/doc\"]",
			"\":(top)doc\"",
			"Command::new(\"git\")",
			"cmd!(\"git grep x\")",
			"Command::new(\"cargo\")",
			"Command::new(env!(\"CARGO\"))",
			"Command::new(\"/bin/sh\")",
			"Command::new(\"bash\")",
			"Command::new(\"python3\")",
			"git2::Repository::discover(\".\")",
			"MetadataCommand::new()",
		],
		true,
	);
}

#[test]
fn walk_that_does_not_start_at_a_plain_folder_is_a_sign() {
	assert_leaves(
		&[
			"fs::read_dir(folder)",
			"folder.read_dir()",
			"map(fs::read_dir)",
			"WalkDir::new(root())",
			"WalkBuilder::new(\"../x\")",
			"glob(&pattern)",
			"use fs::read_dir as list; list(x)",
			"read_dir(Path::new(\"data\"))",
		],
		true,
	);
	assert_leaves(
		&[
			"fs::read_dir(\"data\")",
			"use walkdir::WalkDir; WalkDir::new(\"data\")",
			"read_dir(env!(\"CARGO_MANIFEST_DIR\"))",
			"read_dir(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data\"))",
		],
		false,
	);
}

#[test]
fn folder_of_the_package_that_is_cut_is_a_sign() {
	for cut in [
		"with_file_name(\"doc\")",
		"split(\"crate\")",
		"components()",
		"strip_suffix(\"a\")",
		"replace(\"crate\", \"doc\")",
		"to_str().unwrap()[..9]",
	] {
		for anchor in [
			"env!(\"CARGO_MANIFEST_DIR\")",
			"env::current_dir()",
			"file!()",
			"env!(\"CARGO_BIN_EXE_a\")",
		] {
			assert_leaves(&[&format!("Path::new({anchor}).{cut}")], true);
		}
		assert_leaves(&[&format!("text.{cut}")], false);
	}
}

#[test]
fn code_that_stays_in_its_package_shows_no_sign() {
	assert_leaves(
		&[
			"pub fn plain() {}",
			"for letter in 'a'..'z' {} // see ../..",
			"/// see [guide](../doc/guide.md)\nfn f() {}",
			"fs::read_to_string(\"data/x.txt\")",
			"concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data\")",
			"\"https://example.org/x\"",
			"\"make sure that it works.\"",
			"assert_eq!(\"a\", \"b\")",
		],
		false,
	);
}
