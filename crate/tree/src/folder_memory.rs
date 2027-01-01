use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io;
use std::path::{Path, PathBuf};

use crate::ignore_source::content_digest;
use crate::kept_file::{KeptReader, KeptWriter};
use crate::record::path_of;
use crate::{Entry, EntryKind, ObjectId, Stamp};

const FORMAT: &str = concat!("check listing 2 ", env!("CARGO_PKG_VERSION"));
const NEWEST_COUNT: usize = 4;
const KIND_LIST: [EntryKind; 4] = [
	EntryKind::Executable,
	EntryKind::File,
	EntryKind::Submodule,
	EntryKind::Symlink,
];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct FolderMemory {
	pub file_list: Vec<KnownFile>,
	pub folder_list: Vec<KnownFolder>,
	pub ignored_set: BTreeSet<Vec<u8>>,
	pub rule: u64,
	pub source_list: Vec<(PathBuf, u64)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct KnownFile {
	pub entry: Entry,
	pub is_from_index: bool,
	pub is_untracked: bool,
	pub path: Vec<u8>,
	pub stamp: StampDigest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct KnownFolder {
	pub is_walked: bool,
	pub name_digest: u64,
	pub path: Vec<u8>,
	pub stamp: StampDigest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StampDigest(u64);

impl FolderMemory {
	pub(crate) fn file(&self, path: &[u8]) -> Option<&KnownFile> {
		let position = self
			.file_list
			.binary_search_by(|file| file.path.as_slice().cmp(path))
			.ok()?;
		self.file_list.get(position)
	}

	pub(crate) fn has_folder(&self, path: &[u8]) -> bool {
		self.folder_list
			.binary_search_by(|folder| folder.path.as_slice().cmp(path))
			.is_ok()
	}

	pub(crate) fn has_same_source(&self) -> bool {
		self.source_list
			.iter()
			.all(|(place, content)| content_digest(place) == *content)
	}

	pub(crate) fn keep(&self, place: &Path) -> io::Result<()> {
		let mut writer = KeptWriter::new(FORMAT);
		writer.push_digest(self.rule);
		writer.push_count(self.source_list.len());
		for (path, content) in &self.source_list {
			writer.push_bytes(path.as_os_str().as_encoded_bytes());
			writer.push_digest(*content);
		}
		writer.push_count(self.folder_list.len());
		for folder in &self.folder_list {
			writer.push_bytes(&folder.path);
			writer.push_digest(folder.stamp.0);
			writer.push_digest(folder.name_digest);
			writer.push_count(usize::from(folder.is_walked));
		}
		writer.push_count(self.ignored_set.len());
		for path in &self.ignored_set {
			writer.push_bytes(path);
		}
		writer.push_count(self.file_list.len());
		for file in &self.file_list {
			writer.push_bytes(&file.path);
			writer.push_digest(file.stamp.0);
			push_entry(&mut writer, &file.entry);
			writer.push_count(usize::from(file.is_from_index));
			writer.push_count(usize::from(file.is_untracked));
		}
		writer.keep_among(place, NEWEST_COUNT)
	}

	pub(crate) fn read(place: &Path) -> Option<Self> {
		let mut reader = KeptReader::open(place, FORMAT)?;
		Some(Self {
			rule: reader.digest()?,
			source_list: reader.list(|item| Some((path_of(item.bytes()?), item.digest()?)))?,
			folder_list: reader.list(|item| {
				Some(KnownFolder {
					path: item.bytes()?.to_vec(),
					stamp: StampDigest(item.digest()?),
					name_digest: item.digest()?,
					is_walked: item.number()? == 1,
				})
			})?,
			ignored_set: reader
				.list(|item| item.bytes().map(<[u8]>::to_vec))?
				.into_iter()
				.collect(),
			file_list: reader.list(|item| {
				Some(KnownFile {
					path: item.bytes()?.to_vec(),
					stamp: StampDigest(item.digest()?),
					entry: entry(item)?,
					is_from_index: item.number()? == 1,
					is_untracked: item.number()? == 1,
				})
			})?,
		})
	}
}

impl StampDigest {
	pub(crate) const NONE: Self = Self(0);

	pub(crate) fn of(stamp: &Stamp) -> Self {
		let mut hasher = DefaultHasher::new();
		stamp.hash(&mut hasher);
		Self(hasher.finish().max(1))
	}

	pub(crate) fn of_converted(stamp: &Stamp, attribute: u64) -> Self {
		let mut hasher = DefaultHasher::new();
		(stamp, attribute).hash(&mut hasher);
		Self(hasher.finish().max(1))
	}
}

pub(crate) fn entry(reader: &mut KeptReader) -> Option<Entry> {
	let kind = *KIND_LIST.get(usize::try_from(reader.number()?).ok()?)?;
	Some(Entry {
		id: ObjectId::from_digest(reader.bytes()?),
		kind,
	})
}

pub(crate) fn push_entry(writer: &mut KeptWriter, entry: &Entry) {
	let position = KIND_LIST
		.iter()
		.position(|kind| *kind == entry.kind)
		.unwrap_or(KIND_LIST.len());
	writer.push_count(position);
	writer.push_bytes(entry.id.as_bytes());
}
