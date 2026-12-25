use std::io::{self, IsTerminal as _, Read as _, stdin};

pub(crate) fn piped_input() -> io::Result<Vec<u8>> {
	let mut byte_list = Vec::new();
	if !stdin().is_terminal() {
		let _: usize = stdin().read_to_end(&mut byte_list)?;
	}
	Ok(byte_list)
}
