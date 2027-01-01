use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use crate::attribute_source::AttributeSource;
use crate::disk::{self, OnDisk};
use crate::folder_memory::{FolderMemory, KnownFile, StampDigest};
use crate::index_file::{IndexFile, Touch};
use crate::known_listing::SeenFile;
use crate::private_tree::quoted;
use crate::record::path_of;
use crate::{Entry, Git, ObjectId, parallel};

#[derive(Clone, Copy)]
pub(crate) struct Decider<'round> {
	pub begun: SystemTime,
	pub git: &'round Git<'round>,
	pub index: &'round IndexFile,
	pub memory: Option<&'round FolderMemory>,
	pub root: &'round Path,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Form {
	AsInIndex,
	MayBeConverted,
	Other,
}

struct UndecidedFile<'index> {
	entry: Entry,
	path: &'index [u8],
	position: usize,
	stamp: StampDigest,
}

impl<'round> Decider<'round> {
	fn clean_id_list(self, file_list: &[&UndecidedFile<'_>]) -> Option<Vec<ObjectId>> {
		if file_list.is_empty() {
			return Some(Vec::new());
		}
		let input: Vec<u8> = file_list
			.iter()
			.flat_map(|file| quoted(&path_of(file.path)))
			.collect();
		let call = self
			.git
			.steady_call(&["hash-object", "--stdin-paths"])
			.with_stdin(input);
		let captured = self.git.passed(&call).ok()?;
		ObjectId::parse_list(&captured.stdout).filter(|found| found.len() == file_list.len())
	}

	pub(crate) fn decided_list(self, seen_list: &mut [SeenFile]) -> Option<Vec<KnownFile>> {
		let mut source = AttributeSource::new(self.root, self.index);
		let undecided_list = self.undecided_list(seen_list, &mut source);
		let open_list: Vec<&UndecidedFile<'round>> = undecided_list
			.iter()
			.filter(|file| !self.is_remembered(file))
			.collect();
		let same_set = self.same_set(&open_list)?;
		let is_other =
			|file: &UndecidedFile<'_>| !self.is_remembered(file) && !same_set.contains(file.path);
		if source.has_file_only_in_index() && undecided_list.iter().any(is_other) {
			return None;
		}
		let mut decided_list = Vec::new();
		for file in undecided_list {
			let is_same = !is_other(&file);
			if let Some(seen) = seen_list.get_mut(file.position) {
				seen.touch = if is_same {
					Touch::Untouched
				} else {
					Touch::Touched
				};
			}
			decided_list.extend(is_same.then(|| file.known()));
		}
		Some(decided_list)
	}

	fn form(self, file: &UndecidedFile<'_>) -> Option<Form> {
		let OnDisk::Content(content, kind) = disk::read(self.root, &path_of(file.path)).ok()?
		else {
			return Some(Form::Other);
		};
		let id = file.entry.id;
		Some(if ObjectId::of_blob(id.format(), &content) == id {
			Form::AsInIndex
		} else if kind.is_regular() {
			Form::MayBeConverted
		} else {
			Form::Other
		})
	}

	fn is_remembered(self, file: &UndecidedFile<'_>) -> bool {
		file.stamp != StampDigest::NONE
			&& self
				.memory
				.and_then(|memory| memory.file(file.path))
				.is_some_and(|known| {
					known.is_from_index && known.entry == file.entry && known.stamp == file.stamp
				})
	}

	fn same_set(self, file_list: &[&UndecidedFile<'round>]) -> Option<BTreeSet<&'round [u8]>> {
		let form_list: Vec<Form> = parallel::map(file_list, |file| self.form(file))
			.into_iter()
			.collect::<Option<_>>()?;
		let of_form = |wanted: Form| {
			file_list
				.iter()
				.zip(&form_list)
				.filter(move |(_, form)| **form == wanted)
				.map(|(file, _)| *file)
		};
		let converted_list: Vec<&UndecidedFile<'_>> = of_form(Form::MayBeConverted).collect();
		let clean_list = self.clean_id_list(&converted_list)?;
		let mut same_set: BTreeSet<&[u8]> =
			of_form(Form::AsInIndex).map(|file| file.path).collect();
		same_set.extend(
			converted_list
				.into_iter()
				.zip(clean_list)
				.filter(|(file, clean)| file.entry.id == *clean)
				.map(|(file, _)| file.path),
		);
		Some(same_set)
	}

	fn undecided_list(
		self,
		seen_list: &[SeenFile],
		source: &mut AttributeSource<'round>,
	) -> Vec<UndecidedFile<'round>> {
		self.index
			.file_list()
			.iter()
			.zip(seen_list)
			.enumerate()
			.filter(|(_, (_, seen))| seen.touch == Touch::Undecided)
			.filter_map(|(position, (file, seen))| {
				let sight = seen.sight?;
				let path = self.index.path(file);
				let attribute = source.digest_above(path);
				let stamp = if sight.stamp.is_old_at(self.begun) {
					StampDigest::of_converted(&sight.stamp, attribute)
				} else {
					StampDigest::NONE
				};
				Some(UndecidedFile {
					entry: file.entry,
					path,
					position,
					stamp,
				})
			})
			.collect()
	}
}

impl UndecidedFile<'_> {
	fn known(&self) -> KnownFile {
		KnownFile {
			entry: self.entry,
			is_from_index: true,
			is_untracked: false,
			path: self.path.to_vec(),
			stamp: self.stamp,
		}
	}
}
