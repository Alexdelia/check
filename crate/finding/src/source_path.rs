use std::path::PathBuf;

use crate::byte_text;

const STDIN_NAME_LIST: &[&str] = &["-", "<stdin>", "stdin"];

pub(crate) fn source_path(text: &str) -> Option<PathBuf> {
	(!text.is_empty() && !STDIN_NAME_LIST.contains(&text)).then(|| byte_text::path(text))
}
