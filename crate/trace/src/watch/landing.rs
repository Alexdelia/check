use std::io;

use crate::byte_path::{joined, parent, parent_folder};
use crate::watch::door::{link_text, through_own_door};
use crate::watch::sight::sight;
use crate::way::LONGEST_LINK_CHAIN;

pub(crate) fn landing(path: &[u8], follows: bool, thread: u32) -> io::Result<Option<Vec<u8>>> {
	let mut current = path.to_vec();
	for _ in 0..LONGEST_LINK_CHAIN {
		let above = sight(&parent_folder(&current), true, thread)?;
		let Some(folder) = above.real_folder() else {
			return Ok(None);
		};
		let name = current.get(parent(&current).len()..).unwrap_or_default();
		let real = through_own_door([folder.as_slice(), name].concat(), thread);
		match link_text(&real).filter(|_| follows) {
			Some(target) => current = through_own_door(joined(&folder, &target), thread),
			None => return Ok(Some(real)),
		}
	}
	Ok(None)
}
