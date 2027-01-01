use std::io::{self, ErrorKind};

use crate::byte_path::is_absolute;
use crate::watch::caller::{Caller, descriptor_of, number, place_link};
use crate::watch::door::folder_behind;
use crate::watch::finding::Finding;
use crate::watch::thing::stamp_at;

const LONGEST_CONTROL: u64 = 0x0001_0000;
const RIGHTS: [u8; 8] = [1, 0, 0, 0, 1, 0, 0, 0];

pub(crate) fn handed_over(caller: &mut Caller<'_>, control: u64, length: u64) -> io::Result<()> {
	if control == 0 || length == 0 {
		return Ok(());
	}
	let size = usize::try_from(length.min(LONGEST_CONTROL)).unwrap_or_default();
	let text = caller.byte_list(control, size)?;
	for descriptor in descriptor_list(&text, if caller.is_short { 4 } else { 8 }) {
		let link = place_link(caller.thread, descriptor);
		let behind = match folder_behind(link.as_bytes()) {
			Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
			found => found.ok().flatten(),
		};
		let Some(path) = behind.filter(|path| is_absolute(path)) else {
			continue;
		};
		if let Some(stamp) = stamp_at(&path) {
			caller.tell(Finding::HandedOver(path, stamp));
		}
	}
	Ok(())
}

pub(crate) fn descriptor_list(text: &[u8], word: usize) -> Vec<i32> {
	let start = word.saturating_add(RIGHTS.len());
	let mut found = Vec::new();
	let mut rest = text;
	while let Some((head, _)) = rest.split_at_checked(start) {
		let (length, kind) = head.split_at(word);
		let whole = usize::try_from(number(length)).unwrap_or(usize::MAX);
		if kind == RIGHTS {
			let data = rest.get(start..whole.min(rest.len())).unwrap_or_default();
			found.extend(data.chunks(4).map(number).map(descriptor_of));
		}
		let step = whole.max(start).checked_next_multiple_of(word);
		rest = step.and_then(|at| rest.get(at..)).unwrap_or_default();
	}
	found
}
