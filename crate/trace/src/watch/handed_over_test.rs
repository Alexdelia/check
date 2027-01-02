use crate::watch::handed_over::descriptor_list;

const LONG_WORD: usize = 8;
const OTHER_KIND: i32 = 2;
const RIGHTS_KIND: i32 = 1;
const SHORT_WORD: usize = 4;
const SOCKET_LEVEL: i32 = 1;

fn message(word: usize, kind: i32, data: &[i32]) -> Vec<u8> {
	let content: Vec<u8> = [SOCKET_LEVEL, kind]
		.iter()
		.chain(data)
		.flat_map(|number| number.to_le_bytes())
		.collect();
	let length = content.len().saturating_add(word);
	let mut text = length.to_le_bytes()[..word].to_vec();
	text.extend(content);
	text.resize(text.len().next_multiple_of(word), 0);
	text
}

#[test]
fn every_descriptor_of_every_message_is_found() {
	for word in [LONG_WORD, SHORT_WORD] {
		let text = [
			message(word, OTHER_KIND, &[1_i32, 2_i32, 3_i32]),
			message(word, RIGHTS_KIND, &[7_i32]),
			message(word, RIGHTS_KIND, &[8_i32, 9_i32, 10_i32]),
		]
		.concat();
		assert_eq!(descriptor_list(&text, word), [7_i32, 8_i32, 9_i32, 10_i32]);
	}
}

#[test]
fn broken_text_ends() {
	let text = message(LONG_WORD, RIGHTS_KIND, &[7_i32, 8_i32]);
	assert_eq!(descriptor_list(&text[..20], LONG_WORD), [7_i32]);
	assert_eq!(descriptor_list(&text[..9], LONG_WORD).len(), 0);
	assert_eq!(descriptor_list(&[0; 40], LONG_WORD).len(), 0);
	assert_eq!(descriptor_list(&[255; 40], LONG_WORD).len(), 0);
}
