use crate::byte_text::ByteText;

fn there_and_back(byte_list: &[u8]) -> ByteText {
	let text = serde_json::to_string(&ByteText(byte_list.to_vec())).expect("not written");
	serde_json::from_str(&text).expect("not read")
}

#[test]
fn every_byte_comes_back() {
	let every: Vec<u8> = (0..=u8::MAX).collect();
	assert_eq!(there_and_back(&every).0, every);
	for text in ["", "a\\x41", "\\\\", "\u{e9}\\", "line\nend"] {
		assert_eq!(there_and_back(text.as_bytes()).0, text.as_bytes());
	}
}

#[test]
fn a_broken_escape_is_refused() {
	for text in ["\"\\\\q\"", "\"\\\\x4\"", "\"\\\\xzz\""] {
		assert!(serde_json::from_str::<ByteText>(text).is_err(), "{text}");
	}
}
