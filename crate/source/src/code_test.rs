use crate::Code;

#[test]
fn documentation_with_code_holds_an_example() {
	for text in [
		"/// text\n/// ```\n/// read(\"a\");\n/// ```\n/// parent\nfn f() {}",
		"//! ~~~\n//! read(\"a\");\n//! ~~~",
		"/** ```\n * read(\"a\");\n * ``` */",
		"/// text\n///\n///     read(\"a\");",
		"/// text\n///\n///\tread(\"a\");",
		"/// > ```\n/// > read(\"a\");\n/// > ```",
		"/// - ```\n///   read(\"a\");\n///   ```",
		"#[doc = \"```\\nread(\\\"a\\\");\\n```\"] fn f() {}",
		"#![doc = include_str!(\"a.md\")]",
		"#[cfg_attr(all(), doc = concat!(\"``\", \"`\"))] fn f() {}",
	] {
		assert!(Code::of(text).holds_example(), "{text}");
	}
}

#[test]
fn documentation_without_code_is_no_example() {
	for text in [
		"/// text `a`\nfn f() {}",
		"// ```\nfn f() {}",
		"\"```\"",
		"#![doc = \"a\"]",
	] {
		assert!(!Code::of(text).holds_example(), "{text}");
	}
}
