use std::path::Path;

use regex::bytes::Regex;
use std::sync::LazyLock;

const EGG_LIST: [&[u8]; 2] = [b"#egg=", b"&egg="];
const END_LIST: &[u8] = b"=<>!~;";

static REQUIREMENT_PATH: LazyLock<Option<Regex>> =
	LazyLock::new(|| Regex::new(r"(requirements|constraints).*\.(in|txt)$").ok());

pub(crate) fn lists_requirements(path: &Path) -> bool {
	REQUIREMENT_PATH
		.as_ref()
		.is_some_and(|expression| expression.is_match(path.as_os_str().as_encoded_bytes()))
}

pub(crate) fn requirement_name(line: &[u8]) -> Vec<u8> {
	let egg = EGG_LIST.iter().find_map(|sign| {
		let start = line
			.windows(sign.len())
			.position(|window| window == *sign)?;
		line.get(start.saturating_add(sign.len())..)
	});
	let text = egg.unwrap_or_else(|| {
		let trimmed = line.trim_ascii_start();
		let end = trimmed
			.iter()
			.position(|byte| byte.is_ascii_whitespace() || END_LIST.contains(byte))
			.unwrap_or(trimmed.len());
		trimmed.get(..end).unwrap_or(trimmed)
	});
	text.trim_ascii_end().to_ascii_lowercase()
}
