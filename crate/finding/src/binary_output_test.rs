use crate::binary_output::binary_note;
use crate::plain_text;

fn noise(length: usize) -> Vec<u8> {
	(0..length)
		.scan(7_u32, |state, _| {
			*state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
			state.to_be_bytes().get(1).copied()
		})
		.collect()
}

#[test]
fn output_that_is_not_text_is_its_length() {
	assert_eq!(plain_text(&noise(3000)), "<binary, 3000 bytes>");
	assert_eq!(plain_text(&b"a\0b\0".repeat(10)), "<binary, 40 bytes>");
	assert_eq!(
		binary_note(&[b"\x7fELF\x02\x01\x01".as_slice(), &[0_u8; 57]].concat()).as_deref(),
		Some("<binary, 64 bytes>")
	);
}

#[test]
fn text_of_any_encoding_or_color_stays() {
	for text in [
		b"".as_slice(),
		b"error: bad\n",
		b"\x01\x02\x03",
		b"\x1b[1;31merror\x1b(B\x1b[m\x0f: bad\n",
		b"\xcf\xf0\xe8\xe2\xe5\xf2\n",
		b"src/first.rs\0src/second.rs\0",
		b"10%\r20%\r\x07done\n",
	] {
		assert_eq!(binary_note(text), None, "{text:?}");
	}
}
