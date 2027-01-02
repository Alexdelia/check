use crate::rust_code::rust_code;

#[test]
fn every_byte_of_code_keeps_its_place() {
	let content = b"a \"b\nc\" // \xff\n\xffd 'e'";
	let code = rust_code(content);
	assert_eq!(code.len(), content.len());
	assert_eq!(code.escape_ascii().to_string(), "a   \\n       \\n?d    ");
}
