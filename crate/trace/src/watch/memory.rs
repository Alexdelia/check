use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::unix::fs::FileExt as _;

use crate::watch::allowance::{Allowance, Allowed};
use crate::watch::mapping::is_mapped;

const ADDRESS: u64 = 0x00ff_ffff_ffff_ffff;
const LONGEST_PATH: usize = 4096;
const LONGEST_WORD: usize = 0x0002_0000;
pub(crate) const MOST_OPEN: usize = 8;
const SHORT_PATH: usize = 512;

#[derive(Debug)]
pub(crate) struct Memory {
	allowance: Allowance,
	execution_count: u64,
	open_list: VecDeque<Allowed<(u32, File)>>,
}

impl Memory {
	pub(crate) fn follow(&mut self, execution_count: u64) {
		if self.execution_count != execution_count {
			self.execution_count = execution_count;
			self.forget();
		}
	}

	fn forget(&mut self) {
		self.open_list.clear();
	}

	fn known(&self, thread: u32, address: u64, length: usize) -> Option<Vec<u8>> {
		self.open_list
			.iter()
			.map(Allowed::held)
			.find(|(owner, _)| *owner == thread)
			.map(|(_, file)| bytes_at(file, address, length))
			.filter(|found| !found.is_empty())
	}

	pub(crate) const fn new(allowance: Allowance) -> Self {
		Self {
			allowance,
			execution_count: 0,
			open_list: VecDeque::new(),
		}
	}

	fn opened(&mut self, thread: u32) -> io::Result<File> {
		let name = format!("/proc/{thread}/mem");
		File::open(&name).or_else(|error| {
			if self.open_list.is_empty() {
				return Err(error);
			}
			self.forget();
			File::open(&name)
		})
	}

	pub(crate) fn read(&mut self, thread: u32, address: u64, length: usize) -> io::Result<Vec<u8>> {
		if let Some(found) = self.known(thread, address, length) {
			return Ok(found);
		}
		self.open_list.retain(|open| open.held().0 != thread);
		self.open_list.truncate(MOST_OPEN.saturating_sub(1));
		let file = self.opened(thread)?;
		let found = bytes_at(&file, address, length);
		if let Some(open) = self.allowance.hold(1, (thread, file)) {
			self.open_list.push_front(open);
		}
		Ok(found)
	}

	pub(crate) fn text(&mut self, thread: u32, address: u64) -> io::Result<Option<Vec<u8>>> {
		self.text_within(thread, address, &[SHORT_PATH, LONGEST_PATH])
	}

	fn text_within(
		&mut self,
		thread: u32,
		address: u64,
		length_list: &[usize],
	) -> io::Result<Option<Vec<u8>>> {
		for length in length_list.iter().copied() {
			let mut found = self.read(thread, address, length)?;
			if let Some(end) = found.iter().position(|byte| *byte == 0) {
				found.truncate(end);
				return Ok(Some(found));
			}
			if found.len() < length {
				return refused_after(&found, thread, address).map(|()| None);
			}
		}
		Ok(None)
	}

	pub(crate) fn whole(
		&mut self,
		thread: u32,
		address: u64,
		length: usize,
	) -> io::Result<Vec<u8>> {
		let found = self.read(thread, address, length)?;
		if found.len() < length {
			refused_after(&found, thread, address)?;
		}
		Ok(found)
	}

	pub(crate) fn word(&mut self, thread: u32, address: u64) -> io::Result<Option<Vec<u8>>> {
		self.text_within(thread, address, &[SHORT_PATH, LONGEST_PATH, LONGEST_WORD])
	}
}

fn bytes_at(file: &File, address: u64, length: usize) -> Vec<u8> {
	let mut byte_list = vec![0; length];
	let count = file
		.read_at(&mut byte_list, address & ADDRESS)
		.unwrap_or_default();
	byte_list.truncate(count);
	byte_list
}

fn refused_after(found: &[u8], thread: u32, address: u64) -> io::Result<()> {
	let length = u64::try_from(found.len()).unwrap_or_default();
	if is_mapped(thread, (address & ADDRESS).saturating_add(length)) {
		Err(ErrorKind::PermissionDenied.into())
	} else {
		Ok(())
	}
}
