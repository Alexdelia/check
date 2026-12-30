const CONTROL_SHARE: usize = 20;
const LEAST_LENGTH: usize = 32;
const NUL_SHARE: usize = 4;

pub(crate) fn binary_note(byte_list: &[u8]) -> Option<String> {
	let count =
		|is_wanted: fn(u8) -> bool| byte_list.iter().filter(|byte| is_wanted(**byte)).count();
	let is_over = |found: usize, share: usize| found.saturating_mul(share) > byte_list.len();
	(byte_list.len() >= LEAST_LENGTH
		&& (is_over(count(is_control), CONTROL_SHARE) || is_over(count(is_nul), NUL_SHARE)))
	.then(|| format!("<binary, {length} bytes>", length = byte_list.len()))
}

const fn is_control(byte: u8) -> bool {
	matches!(byte, 0x01..=0x06 | 0x10..=0x1A | 0x1C..=0x1F | 0x7F)
}

const fn is_nul(byte: u8) -> bool {
	byte == 0
}
