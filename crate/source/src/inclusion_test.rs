use crate::Code;

#[test]
fn argument_that_is_not_1_plain_name_hides_the_file() {
	for text in [
		"include_str!(concat!(\"../GUI\", \"DE.md\"))",
		"include_str!(concat!(\"../doc/\", $name, \".md\"))",
		"include_str!($path)",
		"include_bytes!(env!(\"PAGE\"))",
		"include!(concat!(env!(\"OUT_DIR\"), \"/made.rs\"))",
		"include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), $name))",
		"include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/a\", stringify!(b)))",
		"include_str![page!()]",
		"#[doc = page!(\"a\")] fn f() {}",
		"#![doc = concat!(\"a\", page!())]",
		"#[cfg_attr(all(), doc = page!())]",
	] {
		assert!(Code::of(text).hides_inclusion(), "{text}");
	}
}

#[test]
fn plain_name_hides_nothing() {
	for text in [
		"include_str!(\"../GUIDE.md\")",
		"include_str!( \"a.md\", )",
		"include_str!(r\"a.md\")",
		"include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/a\"))",
		"include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/a\", \"/b\",))",
		"#![doc = include_str!(\"../README.md\")]",
		"#[doc = \"text\"] fn f() {}",
		"#[doc(hidden)] fn f() { let doc = made(); }",
		"include_dir(x)",
	] {
		assert!(!Code::of(text).hides_inclusion(), "{text}");
	}
}

#[test]
fn name_that_is_written_with_an_escape_is_hidden() {
	assert!(Code::of("include_str!(\"a\\x2emd\")").hides_inclusion());
	assert!(!Code::of("include_str!(\"a.md\")").hides_inclusion());
}

#[test]
fn name_that_is_cut_in_the_folder_of_the_package_is_hidden() {
	let text = "include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/GUI\", \"DE.md\"))";
	assert!(Code::of(text).hides_inclusion());
}

#[test]
fn included_file_is_told() {
	for (text, expected) in [
		("include_str!(\"../a.md\")", ("../a.md", false)),
		(
			"include!(concat!(\"../GUI\", \"DE.md\",))",
			("../GUIDE.md", false),
		),
		(
			"include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/a\", \"/b\"))",
			("/a/b", true),
		),
		("#[path = \"../x.rs\"] mod x;", ("../x.rs", false)),
		("#[cfg_attr(test, path = \"y.rs\")] mod x;", ("y.rs", false)),
	] {
		let code = Code::of(text);
		let found: Vec<_> = code
			.inclusion_list()
			.iter()
			.map(|inclusion| (inclusion.path(), inclusion.is_from_package))
			.collect();
		assert_eq!(found, [(expected.0.to_owned(), expected.1)], "{text}");
	}
	assert_eq!(
		Code::of("let path = \"a\"; include_str!($x)").inclusion_list(),
		[]
	);
}
