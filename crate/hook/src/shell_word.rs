use std::path::Path;

use std::os::unix::ffi::OsStrExt as _;

pub(crate) fn shell_word(path: &Path) -> Vec<u8> {
	let mut word = vec![b'\''];
	for byte in path.as_os_str().as_bytes() {
		if *byte == b'\'' {
			word.extend_from_slice(br"'\''");
		} else {
			word.push(*byte);
		}
	}
	word.push(b'\'');
	word
}

pub(crate) fn shown_shell_word(path: &Path) -> String {
	String::from_utf8_lossy(&shell_word(path)).into_owned()
}
