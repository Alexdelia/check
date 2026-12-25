const DRAFT_PREFIX: &str = ".check-";
pub const DRAFT_RANDOM_LENGTH: usize = 6;
pub const HELD_DRAFT_SUFFIX: &str = ".held";

#[must_use]
pub fn draft_prefix(process: u32) -> String {
	format!("{DRAFT_PREFIX}{process}-")
}

#[must_use]
pub fn is_draft_name(name: &[u8]) -> bool {
	let Some((process, random)) = str::from_utf8(name)
		.ok()
		.and_then(|text| text.strip_prefix(DRAFT_PREFIX)?.split_once('-'))
	else {
		return false;
	};
	let letters = random
		.strip_suffix(HELD_DRAFT_SUFFIX)
		.unwrap_or(random)
		.as_bytes();
	!process.is_empty()
		&& process.bytes().all(|byte| byte.is_ascii_digit())
		&& letters.len() == DRAFT_RANDOM_LENGTH
		&& letters.iter().all(u8::is_ascii_alphanumeric)
}

pub(crate) fn is_held_name(name: &[u8]) -> bool {
	is_draft_name(name) && name.ends_with(HELD_DRAFT_SUFFIX.as_bytes())
}
