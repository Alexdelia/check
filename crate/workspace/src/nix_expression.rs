use crate::nix_literal::{block_comment_length, line_length};

const CLOSING_LIST: &[u8] = b")]}";
const OPENING_LIST: &[u8] = b"([{";

pub(crate) fn expression_length(text: &[u8], end_list: &[u8]) -> usize {
	let mut depth = 0_usize;
	let mut at = 0_usize;
	while let Some(rest) = text.get(at..)
		&& let Some(&byte) = rest.first()
	{
		if depth == 0 && end_list.contains(&byte) {
			return at;
		}
		if CLOSING_LIST.contains(&byte) {
			let Some(outer) = depth.checked_sub(1) else {
				return at;
			};
			depth = outer;
		} else if OPENING_LIST.contains(&byte) {
			depth = depth.saturating_add(1);
		} else {
			at = at.saturating_add(quiet_length(rest)).saturating_sub(1);
		}
		at = at.saturating_add(1);
	}
	text.len()
}

fn indented_text_length(text: &[u8]) -> usize {
	let mut at = 2_usize;
	while let Some(rest) = text.get(at..) {
		at = at.saturating_add(match rest {
			[] => return text.len(),
			[b'\'', b'\'', b'\'' | b'$', ..] => 3,
			[b'\'', b'\'', b'\\', ..] => 4,
			[b'\'', b'\'', ..] => return at.saturating_add(2),
			[b'$', b'{', ..] => interpolation_length(rest),
			_ => 1,
		});
	}
	text.len()
}

fn interpolation_length(text: &[u8]) -> usize {
	text.get(2..).map_or(text.len(), |inside| {
		expression_length(inside, b"}").saturating_add(3)
	})
}

fn quiet_length(text: &[u8]) -> usize {
	match text {
		[b'#', ..] => line_length(text),
		[b'/', b'*', ..] => block_comment_length(text),
		[b'"', ..] => text_length(text),
		[b'\'', b'\'', ..] => indented_text_length(text),
		_ => 1,
	}
}

fn text_length(text: &[u8]) -> usize {
	let mut at = 1_usize;
	while let Some(rest) = text.get(at..) {
		at = at.saturating_add(match rest {
			[] => return text.len(),
			[b'"', ..] => return at.saturating_add(1),
			[b'\\', ..] => 2,
			[b'$', b'{', ..] => interpolation_length(rest),
			_ => 1,
		});
	}
	text.len()
}
