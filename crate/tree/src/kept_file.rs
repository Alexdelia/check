use std::fs;
use std::hash::{DefaultHasher, Hasher as _};
use std::io::{self, Write as _};
use std::iter;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use tempfile::NamedTempFile;

const CONTINUED_BIT: u8 = 0x80;
const DIGEST_SIZE: usize = 8;
const GROUP_SIZE: u32 = 7;

#[derive(Debug)]
pub struct KeptReader {
	byte_list: Vec<u8>,
	position: usize,
}

#[derive(Debug)]
pub struct KeptWriter {
	byte_list: Vec<u8>,
}

impl KeptReader {
	pub fn bytes(&mut self) -> Option<&[u8]> {
		let size = usize::try_from(self.number()?).ok()?;
		self.take(size)
	}

	pub fn digest(&mut self) -> Option<u64> {
		self.take(DIGEST_SIZE)?
			.try_into()
			.ok()
			.map(u64::from_le_bytes)
	}

	pub fn list<Item, Read>(&mut self, mut read: Read) -> Option<Vec<Item>>
	where
		Read: FnMut(&mut Self) -> Option<Item>,
	{
		let count = self.number()?;
		iter::repeat_with(|| read(self))
			.take(usize::try_from(count).ok()?)
			.collect()
	}

	pub fn number(&mut self) -> Option<u64> {
		let mut number = 0;
		let mut shift = 0;
		loop {
			let byte = *self.take(1)?.first()?;
			number |= u64::from(byte & !CONTINUED_BIT).checked_shl(shift)?;
			if byte & CONTINUED_BIT == 0 {
				return Some(number);
			}
			shift = shift.checked_add(GROUP_SIZE)?;
		}
	}

	#[must_use]
	pub fn open(place: &Path, format: &str) -> Option<Self> {
		let mut byte_list = fs::read(place).ok()?;
		let (content, sum) = byte_list.split_last_chunk::<DIGEST_SIZE>()?;
		if u64::from_le_bytes(*sum) != digest(content) {
			return None;
		}
		byte_list.truncate(content.len());
		let mut reader = Self {
			byte_list,
			position: 0,
		};
		(reader.bytes()? == format.as_bytes()).then_some(reader)
	}

	fn take(&mut self, count: usize) -> Option<&[u8]> {
		let end = self.position.checked_add(count)?;
		let taken = self.byte_list.get(self.position..end)?;
		self.position = end;
		Some(taken)
	}
}

impl KeptWriter {
	pub fn keep(mut self, place: &Path) -> io::Result<()> {
		let sum = digest(&self.byte_list);
		self.push_digest(sum);
		let folder = place.parent().unwrap_or(place);
		fs::create_dir_all(folder)?;
		let mut draft = NamedTempFile::new_in(folder)?;
		draft.write_all(&self.byte_list)?;
		draft
			.persist(place)
			.map(drop)
			.map_err(|failure| failure.error)
	}

	pub fn keep_among(self, place: &Path, count: usize) -> io::Result<()> {
		self.keep(place)?;
		remove_older(place.parent().unwrap_or(place), count)
	}

	#[must_use]
	pub fn new(format: &str) -> Self {
		let mut writer = Self {
			byte_list: Vec::new(),
		};
		writer.push_bytes(format.as_bytes());
		writer
	}

	pub fn push_bytes(&mut self, byte_list: &[u8]) {
		self.push_count(byte_list.len());
		self.byte_list.extend_from_slice(byte_list);
	}

	pub fn push_count(&mut self, count: usize) {
		self.push_number(u64::try_from(count).unwrap_or(u64::MAX));
	}

	pub fn push_digest(&mut self, value: u64) {
		self.byte_list.extend_from_slice(&value.to_le_bytes());
	}

	pub fn push_number(&mut self, number: u64) {
		let mut rest = number;
		loop {
			let [low, ..] = rest.to_le_bytes();
			rest >>= GROUP_SIZE;
			if rest == 0 {
				self.byte_list.push(low);
				return;
			}
			self.byte_list.push(low | CONTINUED_BIT);
		}
	}
}

pub(crate) fn digest(byte_list: &[u8]) -> u64 {
	let mut hasher = DefaultHasher::new();
	hasher.write(byte_list);
	hasher.finish()
}

fn remove_older(folder: &Path, count: usize) -> io::Result<()> {
	let mut dated_list: Vec<(SystemTime, PathBuf)> = fs::read_dir(folder)?
		.filter_map(Result::ok)
		.filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
		.collect();
	dated_list.sort_unstable_by(|left, right| right.cmp(left));
	for (_, path) in dated_list.iter().skip(count) {
		let _: Option<()> = fs::remove_file(path).ok();
	}
	Ok(())
}
