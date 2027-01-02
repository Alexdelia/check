use crate::unquoted::unquoted;

const COMMENT: &[u8] = b"#";
const NAME: &[u8] = b"shellcheck";
const SHELL: &[u8] = b"shell=";

pub(crate) fn directive_shell(head: &[u8]) -> Option<&[u8]> {
	head.split(|&byte| byte == b'\n').find_map(named_shell)
}

fn named_shell(line: &[u8]) -> Option<&[u8]> {
	let text = line.trim_ascii().strip_prefix(COMMENT)?.trim_ascii_start();
	let mut word_list = text
		.split(u8::is_ascii_whitespace)
		.filter(|word| !word.is_empty());
	if word_list.next() != Some(NAME) {
		return None;
	}
	word_list
		.take_while(|word| !word.starts_with(COMMENT))
		.find_map(|word| word.strip_prefix(SHELL))
		.map(unquoted)
}
