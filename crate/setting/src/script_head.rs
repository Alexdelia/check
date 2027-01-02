use std::path::Path;

const BYTE_ORDER_MARK: &[u8] = b"\xef\xbb\xbf";
const COMMENT: u8 = b'#';
const HIDDEN: u8 = b'.';
const LENGTH_LIMIT: usize = 64 * 1024;
const LINE_END: u8 = b'\n';

#[must_use]
pub fn may_be_script(path: &Path, executable: bool) -> bool {
	executable
		|| path.extension().is_none()
		|| path
			.file_name()
			.is_some_and(|name| name.as_encoded_bytes().first() == Some(&HIDDEN))
}

#[must_use]
pub fn script_head(content: &[u8]) -> &[u8] {
	let text = content.strip_prefix(BYTE_ORDER_MARK).unwrap_or(content);
	let start = text.get(..LENGTH_LIMIT).unwrap_or(text);
	let length = start
		.split_inclusive(|&byte| byte == LINE_END)
		.take_while(|line| is_before_a_command(line))
		.map(<[u8]>::len)
		.sum();
	start.get(..length).unwrap_or(start)
}

fn is_before_a_command(line: &[u8]) -> bool {
	line.trim_ascii_start()
		.first()
		.is_none_or(|&byte| byte == COMMENT)
}
