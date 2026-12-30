use std::ffi::OsString;
use std::path::{Path, PathBuf};

use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};

const ESCAPED_QUOTE: &[u8] = br"'\''";
const QUOTE: u8 = b'\'';

pub(crate) fn shell_word(path: &Path) -> Vec<u8> {
	let mut word = vec![QUOTE];
	for byte in path.as_os_str().as_bytes() {
		if *byte == QUOTE {
			word.extend_from_slice(ESCAPED_QUOTE);
		} else {
			word.push(*byte);
		}
	}
	word.push(QUOTE);
	word
}

pub(crate) fn shown_shell_word(path: &Path) -> String {
	String::from_utf8_lossy(&shell_word(path)).into_owned()
}

pub(crate) fn unquoted(text: &[u8]) -> Option<PathBuf> {
	let mut rest = text.strip_prefix(&[QUOTE])?;
	let mut found = Vec::new();
	loop {
		if let Some(after) = rest.strip_prefix(ESCAPED_QUOTE) {
			found.push(QUOTE);
			rest = after;
			continue;
		}
		let (byte, after) = rest.split_first()?;
		if *byte == QUOTE {
			return Some(PathBuf::from(OsString::from_vec(found)));
		}
		found.push(*byte);
		rest = after;
	}
}
