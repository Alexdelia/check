use std::path::Path;

use crate::shebang::{interpreter, passed_on_list, stem};

const NAME_END_LIST: [&[u8]; 2] = [b".fish", b".zsh"];
const NAME_START: &[u8] = b".zsh";
const PROGRAM_LIST: [&[u8]; 2] = [b"fish", b"zsh"];

pub(crate) fn has_foreign_name(path: &Path) -> bool {
	path.file_name().is_some_and(|name| {
		let text = name.as_encoded_bytes();
		text.starts_with(NAME_START) || NAME_END_LIST.iter().any(|end| text.ends_with(end))
	})
}

pub(crate) fn starts_foreign_shell(head: &[u8]) -> bool {
	interpreter(head)
		.into_iter()
		.chain(passed_on_list(head))
		.any(|program| PROGRAM_LIST.contains(&stem(program)))
}
