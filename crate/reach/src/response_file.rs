use std::ffi::{OsStr, OsString};
use std::io;
use std::mem;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::Path;

const DEEPEST: usize = 16;
const DRIVER_PREFIX: &[u8] = b"-Wl,";
const ESCAPE: u8 = b'\\';
const MARK: u8 = b'@';
const NEXT_OPTION: &str = "-Xlinker";

pub fn expanded(
	argument_list: &[OsString],
	read: &dyn Fn(&Path) -> io::Result<Vec<u8>>,
) -> io::Result<Vec<OsString>> {
	let mut found = Vec::new();
	push_expanded(argument_list, read, 0, &mut found)?;
	Ok(found)
}

fn option_list_with_a_file(argument: &OsStr) -> Option<Vec<OsString>> {
	let option_list = argument.as_bytes().strip_prefix(DRIVER_PREFIX)?;
	let part_list = option_list.split(|byte| *byte == b',');
	part_list
		.clone()
		.any(|option| option.starts_with(&[MARK]))
		.then(|| {
			part_list
				.flat_map(|option| {
					[
						OsString::from(NEXT_OPTION),
						OsStr::from_bytes(option).to_owned(),
					]
				})
				.collect()
		})
}

fn push_expanded(
	argument_list: &[OsString],
	read: &dyn Fn(&Path) -> io::Result<Vec<u8>>,
	depth: usize,
	found: &mut Vec<OsString>,
) -> io::Result<()> {
	if depth > DEEPEST {
		return Err(io::Error::other("a response file names itself"));
	}
	for argument in argument_list {
		if let Some(option_list) = option_list_with_a_file(argument) {
			push_expanded(&option_list, read, depth.saturating_add(1), found)?;
			continue;
		}
		let content = argument
			.as_bytes()
			.strip_prefix(&[MARK])
			.map(|path| read(Path::new(OsStr::from_bytes(path))));
		match content {
			None => found.push(argument.clone()),
			Some(Err(error)) if error.kind() == io::ErrorKind::NotFound => {
				found.push(argument.clone());
			}
			Some(text) => push_expanded(&split(&text?), read, depth.saturating_add(1), found)?,
		}
	}
	Ok(())
}

fn split(text: &[u8]) -> Vec<OsString> {
	let mut found = Vec::new();
	let mut word = Vec::new();
	let mut is_word = false;
	let mut quote = None;
	let mut rest = text.iter().copied();
	while let Some(byte) = rest.next() {
		if byte == ESCAPE {
			word.extend(rest.next());
			is_word = true;
		} else if quote == Some(byte) {
			quote = None;
		} else if quote.is_some() {
			word.push(byte);
		} else if matches!(byte, b'"' | b'\'') {
			quote = Some(byte);
			is_word = true;
		} else if byte.is_ascii_whitespace() {
			if mem::take(&mut is_word) {
				found.push(OsString::from_vec(mem::take(&mut word)));
			}
		} else {
			word.push(byte);
			is_word = true;
		}
	}
	if is_word {
		found.push(OsString::from_vec(word));
	}
	found
}
