use crate::no_comment::cursor::Cursor;

pub(super) fn after_regex_literal<'content>(
	cursor: &Cursor<'content>,
) -> Result<Cursor<'content>, usize> {
	let mut closing = *cursor;
	closing.advance(1);
	let mut in_class = false;
	while let Some(byte) = closing.byte() {
		match byte {
			b'\n' => break,
			b'\\' if closing.byte_at(1) != Some(b'\n') => closing.advance(2),
			b'/' if !in_class => {
				closing.advance(1);
				return Ok(closing);
			}
			_ => {
				in_class = byte == b'[' || (in_class && byte != b']');
				closing.advance(1);
			}
		}
	}
	Err(closing.position())
}
