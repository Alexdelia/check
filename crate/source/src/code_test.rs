use crate::Code;

#[test]
fn example_is_the_code_of_the_documentation() {
	for text in [
		"/// text\n/// ```\n/// read(\"a\");\n/// ```\n/// parent\nfn f() {}",
		"//! ~~~\n//! read(\"a\");\n//! ~~~",
		"/** ```\n * read(\"a\");\n * ``` */",
		"/// text\n///\n///     read(\"a\");",
		"#[doc = \"```\\nread(\\\"a\\\");\\n```\"] fn f() {}",
	] {
		let example = Code::of(text).example().unwrap();
		assert_eq!(example.literal_list().collect::<Vec<_>>(), ["a"], "{text}");
		assert!(!example.leaves(), "{text}");
	}
}

#[test]
fn documentation_without_code_is_no_example() {
	for text in ["/// text `a`\nfn f() {}", "// ```\nfn f() {}", "\"```\""] {
		assert!(Code::of(text).example().is_none(), "{text}");
	}
}

#[test]
fn documentation_of_another_file_is_seen() {
	assert!(Code::of("#![doc = include_str!(\"a.md\")]").includes_documentation());
	assert!(!Code::of("#![doc = \"a\"]").includes_documentation());
}
