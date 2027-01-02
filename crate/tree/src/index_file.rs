use std::fs::{File, Metadata};
use std::io;
use std::ops::Range;
use std::path::Path;

use crate::index_reader::{ExtensionName, IndexReader};
use crate::index_stamp::{IndexStamp, IndexTime};
use crate::{Entry, EntryKind, ObjectFormat, ObjectId, disk};

const ASSUME_UNCHANGED_FLAG: u16 = 0x8000;
const EXTENDED_FLAG: u16 = 0x4000;
const LEAST_ENTRY_SIZE: usize = 62;
const LONG_NAME: u16 = 0x0fff;
const PADDING: usize = 8;
const PREFIXED_VERSION: u32 = 4;
const SIGNATURE: &[u8] = b"DIRC";
pub(crate) const SPLIT: ExtensionName = *b"link";
const STAGE_MASK: u16 = 0x3000;
const VERSION_RANGE: Range<u32> = 2..5;

#[derive(Debug, Default)]
pub(crate) struct IndexFile {
	extension_list: Vec<ExtensionName>,
	file_list: Vec<IndexedFile>,
	name_list: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct IndexedFile {
	pub entry: Entry,
	pub flag_set: u32,
	pub is_in_second_of_index: bool,
	pub is_trusted: bool,
	pub name: Range<usize>,
	pub stamp: IndexStamp,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Touch {
	Touched,
	Undecided,
	Untouched,
}

struct Parser<'byte> {
	format: ObjectFormat,
	index: IndexFile,
	is_prefixed: bool,
	reader: IndexReader<'byte>,
	written: IndexTime,
}

impl IndexFile {
	pub(crate) const fn file_list(&self) -> &[IndexedFile] {
		self.file_list.as_slice()
	}

	pub(crate) fn has_extension(&self, name: ExtensionName) -> bool {
		self.extension_list.contains(&name)
	}

	pub(crate) fn find(&self, path: &[u8]) -> Option<&IndexedFile> {
		let position = self
			.file_list
			.partition_point(|file| self.path(file) < path);
		self.file_list
			.get(position)
			.filter(|file| self.path(file) == path)
	}

	pub(crate) fn is_submodule(&self, path: &[u8]) -> bool {
		self.find(path).is_some_and(IndexedFile::is_submodule)
	}

	fn names_each_file(&self) -> bool {
		self.file_list.iter().all(|file| !file.name.is_empty())
	}

	pub(crate) fn parse_any(
		byte_list: &[u8],
		format: ObjectFormat,
		written: IndexTime,
	) -> Option<Self> {
		let mut reader = IndexReader::new(byte_list);
		if reader.take(SIGNATURE.len())? != SIGNATURE {
			return None;
		}
		let version = reader.number()?;
		let count = usize::try_from(reader.number()?).ok()?;
		if !VERSION_RANGE.contains(&version) || count > byte_list.len().div_euclid(LEAST_ENTRY_SIZE)
		{
			return None;
		}
		let mut parser = Parser {
			format,
			index: Self {
				extension_list: Vec::new(),
				file_list: Vec::with_capacity(count),
				name_list: Vec::with_capacity(byte_list.len()),
			},
			is_prefixed: version == PREFIXED_VERSION,
			reader,
			written,
		};
		for _ in 0..count {
			parser.file()?;
		}
		parser.index.extension_list = parser.reader.extension_list(format.size())?;
		Some(parser.index).filter(|index| index.has_extension(SPLIT) || index.names_each_file())
	}

	pub(crate) fn parse(
		byte_list: &[u8],
		format: ObjectFormat,
		written: IndexTime,
	) -> Option<Self> {
		Self::parse_any(byte_list, format, written).filter(|index| {
			index
				.extension_list
				.iter()
				.all(|[first, ..]| first.is_ascii_uppercase())
		})
	}

	pub(crate) fn path(&self, file: &IndexedFile) -> &[u8] {
		self.name_list.get(file.name.clone()).unwrap_or_default()
	}

	pub(crate) fn read(path: &Path, format: ObjectFormat) -> io::Result<Option<Self>> {
		let mut file = File::open(path)?;
		let written = IndexStamp::of(&file.metadata()?).modified;
		let mut byte_list = Vec::new();
		let _: u64 = io::copy(&mut file, &mut byte_list)?;
		Ok(Self::parse(&byte_list, format, written))
	}
}

impl IndexedFile {
	pub(crate) fn is_submodule(&self) -> bool {
		self.entry.kind == EntryKind::Submodule
	}

	pub(crate) fn touch(&self, seen: Option<&Metadata>) -> Touch {
		let Some(metadata) =
			seen.filter(|found| self.is_trusted && disk::kind_of(found) == Some(self.entry.kind))
		else {
			return Touch::Touched;
		};
		let stamp = IndexStamp::of(metadata);
		let is_same = stamp == self.stamp;
		let is_smudged =
			self.stamp.is_smudged_form_of(&stamp) && !(is_same && self.entry.id.is_of_nothing());
		if is_smudged || (is_same && self.is_in_second_of_index) {
			Touch::Undecided
		} else if is_same {
			Touch::Untouched
		} else {
			Touch::Touched
		}
	}
}

impl Parser<'_> {
	fn file(&mut self) -> Option<()> {
		let begin = self.reader.position();
		let changed = self.reader.time()?;
		let modified = self.reader.time()?;
		let _device = self.reader.number()?;
		let inode = self.reader.number()?;
		let kind = kind_of(self.reader.number()?)?;
		let _owner = self.reader.number()?;
		let _group = self.reader.number()?;
		let size = self.reader.number()?;
		let id = ObjectId::from_digest(self.reader.take(self.format.size())?);
		let flag = self.reader.short()?;
		let extended = if flag & EXTENDED_FLAG == 0 {
			0
		} else {
			self.reader.short()?
		};
		let name = self.name(flag & LONG_NAME, begin)?;
		self.index.file_list.push(IndexedFile {
			entry: Entry { id, kind },
			flag_set: (u32::from(flag & (ASSUME_UNCHANGED_FLAG | STAGE_MASK)) << u16::BITS)
				| u32::from(extended),
			is_in_second_of_index: modified.second.max(changed.second) >= self.written.second,
			is_trusted: flag & (ASSUME_UNCHANGED_FLAG | STAGE_MASK) == 0
				&& extended == 0
				&& kind != EntryKind::Submodule,
			name,
			stamp: IndexStamp {
				changed,
				inode,
				modified,
				size,
			},
		});
		Some(())
	}

	fn name(&mut self, length: u16, begin: usize) -> Option<Range<usize>> {
		let start = self.index.name_list.len();
		if self.is_prefixed {
			let previous = self
				.index
				.file_list
				.last()
				.map_or(0..0, |file| file.name.clone());
			let kept = previous.len().checked_sub(self.reader.offset()?)?;
			let prefix = previous.start..previous.start.checked_add(kept)?;
			self.index.name_list.extend_from_within(prefix);
			self.index.name_list.extend_from_slice(self.reader.text()?);
			let _: &[u8] = self.reader.take(1)?;
		} else {
			let name = if length == LONG_NAME {
				self.reader.text()?
			} else {
				self.reader.take(usize::from(length))?
			};
			self.index.name_list.extend_from_slice(name);
			let read = self.reader.position().checked_sub(begin)?;
			let _: &[u8] = self.reader.take(PADDING.checked_sub(read % PADDING)?)?;
		}
		Some(start..self.index.name_list.len())
	}
}

const fn kind_of(mode: u32) -> Option<EntryKind> {
	match mode {
		0o100_644 | 0o100_664 => Some(EntryKind::File),
		0o100_755 => Some(EntryKind::Executable),
		0o120_000 => Some(EntryKind::Symlink),
		0o160_000 => Some(EntryKind::Submodule),
		_ => None,
	}
}
