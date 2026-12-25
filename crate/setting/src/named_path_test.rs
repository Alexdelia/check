use std::path::Path;

use crate::Listing;
use crate::named_path::source_scan;

fn target_list(file_list: &[(&str, &str)], document_list: &[&str]) -> Vec<String> {
	let path_list: Vec<&Path> = file_list.iter().map(|&(path, _)| Path::new(path)).collect();
	let candidate_list: Vec<&Path> = document_list.iter().map(Path::new).collect();
	let read_list = |wanted: &[&Path]| {
		wanted
			.iter()
			.map(|&path| {
				file_list
					.iter()
					.find(|&&(name, _)| Path::new(name) == path)
					.map(|&(_, text)| text.as_bytes().to_vec())
			})
			.collect()
	};
	let listing = Listing {
		path_list: &path_list,
		read_list: &read_list,
	};
	let mut found: Vec<String> = source_scan(&listing, &candidate_list)
		.named_list
		.into_iter()
		.map(|named| named.target.display().to_string())
		.collect();
	found.sort_unstable();
	found.dedup();
	found
}

#[test]
fn document_is_found_by_its_name_in_any_source() {
	for text in [
		"include_str!(\"../README.md\")",
		"include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/README.md\"))",
		"#[doc = include_str!(r\"README.md\")]",
		"#![doc = include_str!(\"../doc/a.md\")]\n#![doc = include_str!(\"../README.md\")]",
	] {
		assert_eq!(
			target_list(&[("a/src/lib.rs", text)], &["a/README.md"]),
			["a/README.md"],
			"{text}"
		);
	}
	assert_eq!(
		target_list(
			&[("a/Cargo.toml", "readme = 'README.md'\n")],
			&["a/README.md"]
		),
		["a/README.md"]
	);
}

#[test]
fn folder_of_documents_is_found_by_its_path() {
	for text in [
		"include_dir!(\"$CARGO_MANIFEST_DIR/doc\")",
		"concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/doc\")",
		"read_dir(\"../doc/\")",
	] {
		assert_eq!(
			target_list(&[("a/src/lib.rs", text)], &["a/doc/b.md"]),
			["a/doc"],
			"{text}"
		);
	}
	assert_eq!(
		target_list(&[("a/src/lib.rs", "\"doc\"")], &["a/doc/b.md"]),
		[""; 0]
	);
}

#[test]
fn name_that_is_only_a_part_is_not_found() {
	for text in [
		"\"OLD-README.md\"",
		"// README.md is long",
		"\"README.md.bak\"",
		"\"x\"",
	] {
		assert!(
			target_list(&[("src/lib.rs", text)], &["README.md"]).is_empty(),
			"{text}"
		);
	}
	assert_eq!(
		target_list(&[("note.txt", "\"README.md\"")], &["README.md"]),
		[""; 0]
	);
}

#[test]
fn name_with_letters_of_a_pattern_is_found() {
	assert_eq!(
		target_list(
			&[("src/lib.rs", "\"a+(b).md\" \"\u{e9}.md\"")],
			&["a+(b).md", "\u{e9}.md"]
		),
		["a+(b).md", "\u{e9}.md"]
	);
}

#[test]
fn many_documents_are_still_found() {
	let name_list: Vec<String> = (0_u32..2_500)
		.map(|number| format!("a-long-name-of-a-document-{number}.md"))
		.collect();
	let document_list: Vec<&str> = name_list.iter().map(String::as_str).collect();
	assert_eq!(
		target_list(
			&[("src/lib.rs", "\"a-long-name-of-a-document-2499.md\"")],
			&document_list
		),
		["a-long-name-of-a-document-2499.md"]
	);
}

#[test]
fn name_that_is_built_names_what_it_may_be() {
	let document_list = ["a/doc/en.md", "a/doc/fr.md", "a/note.md", "a/x.txt"];
	for (text, expected) in [
		(
			"format!(\"{name}.md\")",
			["a/doc/en.md", "a/doc/fr.md", "a/note.md"].as_slice(),
		),
		("format!(\"{folder}/e{}.md\")", &["a/doc/en.md"]),
		("format!(\"doc/{name}\")", &["a/doc"]),
		("format!(\"{name}.rs\")", &[]),
		("format!(\"{name}\")", &[]),
	] {
		assert_eq!(
			target_list(&[("a/src/lib.rs", text)], &document_list),
			expected,
			"{text}"
		);
	}
}
