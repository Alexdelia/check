const DRAFT_PREFIX: &str = ".check-";
pub const DRAFT_RANDOM_LENGTH: usize = 6;
pub const HELD_DRAFT_SUFFIX: &str = ".held";

#[must_use]
pub fn draft_owner(name: &[u8]) -> Option<&str> {
	let (process, random) = str::from_utf8(name)
		.ok()?
		.strip_prefix(DRAFT_PREFIX)?
		.split_once('-')?;
	let letters = random
		.strip_suffix(HELD_DRAFT_SUFFIX)
		.unwrap_or(random)
		.as_bytes();
	let is_own_name = !process.is_empty()
		&& process.bytes().all(|byte| byte.is_ascii_digit())
		&& letters.len() == DRAFT_RANDOM_LENGTH
		&& letters.iter().all(u8::is_ascii_alphanumeric);
	is_own_name.then_some(process)
}

#[must_use]
pub fn draft_prefix(process: u32) -> String {
	format!("{DRAFT_PREFIX}{process}-")
}

pub(crate) fn is_draft_path(path: &[u8]) -> bool {
	path.rsplit(|byte| *byte == b'/')
		.next()
		.is_some_and(|name| draft_owner(name).is_some())
}
