use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use launcher::Place;

use crate::byte_path::path_buf;
use crate::watch::caller::{Caller, WORKING_FOLDER, number, place_link};
use crate::watch::door::folder_behind;

const AT_ONCE: usize = 64;
const MOST_ROUNDS: usize = 0x4000;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Program {
	pub argument_list: Vec<OsString>,
	pub directory: PathBuf,
}

impl Program {
	pub(crate) fn started_by(caller: &mut Caller<'_>, place: Place) -> io::Result<Self> {
		let list = caller.argument(place.path.saturating_add(1));
		let door = place_link(caller.thread, WORKING_FOLDER);
		Ok(Self {
			argument_list: word_list(caller, list)?,
			directory: folder_behind(door.as_bytes())?.map_or_default(path_buf),
		})
	}
}

fn word_list(caller: &mut Caller<'_>, list: u64) -> io::Result<Vec<OsString>> {
	let mut found = Vec::new();
	if list == 0 {
		return Ok(found);
	}
	let size = if caller.is_short { 4 } else { 8 };
	let length = AT_ONCE.saturating_mul(size);
	let mut at = list;
	for _ in 0..MOST_ROUNDS {
		let text = caller.byte_list(at, length)?;
		for address in text.chunks_exact(size).map(number) {
			if address == 0 {
				return Ok(found);
			}
			let word = caller.memory.word(caller.thread, address)?;
			found.push(OsString::from_vec(
				word.ok_or(ErrorKind::ArgumentListTooLong)?,
			));
		}
		if text.len() < length {
			break;
		}
		at = at.saturating_add(u64::try_from(length).unwrap_or_default());
	}
	Err(ErrorKind::ArgumentListTooLong.into())
}
