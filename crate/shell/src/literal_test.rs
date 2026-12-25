use crate::literal::Literal;

#[test]
fn text_is_readable_and_other_bytes_survive() {
	for (byte_list, json) in [
		(b"-I \"x\"".as_slice(), r#""-I \"x\"""#),
		(b"".as_slice(), "\"\""),
		(b"a\xff".as_slice(), "[97,255]"),
	] {
		let literal = Literal::from(byte_list);
		assert_eq!(serde_json::to_string(&literal).unwrap(), json);
		assert_eq!(serde_json::from_str::<Literal>(json).unwrap(), literal);
		assert_eq!(literal.as_ref(), byte_list);
	}
}
