use crate::byte_search::{byte_position, byte_position_list};

#[test]
fn byte_position_is_the_first_occurrence() {
	assert_eq!(byte_position(b"abcb", b'b'), Some(1));
	assert_eq!(byte_position(b"b", b'b'), Some(0));
	assert_eq!(byte_position(b"abc", b'd'), None);
	assert_eq!(byte_position(b"", b'd'), None);
}

#[test]
fn byte_position_list_holds_every_occurrence() {
	assert_eq!(
		byte_position_list(b"baab", b'b').collect::<Vec<_>>(),
		[0, 3]
	);
	assert_eq!(byte_position_list(b"", b'b').count(), 0);
}
