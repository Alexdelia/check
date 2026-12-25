use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::included_file_set;

fn included_list(name: &str, text: &str) -> Vec<PathBuf> {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	let source = root.join(name);
	fs::create_dir_all(source.parent().unwrap()).unwrap();
	fs::write(source, text).unwrap();
	fs::write(root.join("a/Cargo.toml"), "").unwrap();
	included_file_set(root, [PathBuf::from(name)].iter())
		.into_iter()
		.map(|path| path.strip_prefix(root).unwrap().to_path_buf())
		.collect()
}

#[test]
fn file_that_a_source_includes_is_found() {
	for (text, name_list) in [
		("include!(\"../gen.rs\");", ["a/gen.rs"].as_slice()),
		("#![doc = include_str!( \"x.md\" )]", &["a/src/x.md"]),
		("#[path = \"../b.rs\"]\nmod b;", &["a/b.rs"]),
		(
			"include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/x\"))",
			&["a/data/x"],
		),
		(
			"include_str!(concat!(\"../GUI\", \"DE.md\"))",
			&["a/GUIDE.md"],
		),
		("include!(concat!(env!(\"OUT_DIR\"), \"/made.rs\"));", &[]),
		("include!(", &[]),
	] {
		let expected: Vec<PathBuf> = name_list.iter().map(PathBuf::from).collect();
		assert_eq!(included_list("a/src/lib.rs", text), expected, "{text}");
	}
}

#[test]
fn source_without_documentation_is_left_out() {
	for name in ["a/tests/run.rs", "a/note.txt"] {
		assert_eq!(
			included_list(name, "include!(\"x.rs\");"),
			Vec::<PathBuf>::new(),
			"{name}"
		);
	}
}
