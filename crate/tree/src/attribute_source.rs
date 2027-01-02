use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::Path;

use crate::attribute_answer::ATTRIBUTE_FILE;
use crate::ignore_source::content_digest;
use crate::index_file::IndexFile;
use crate::record::path_of;
use crate::tracked_folder::parent;

#[derive(Debug)]
pub(crate) struct AttributeSource<'index> {
	digest_map: HashMap<&'index [u8], u64>,
	has_file_only_in_index: bool,
	index: &'index IndexFile,
	root: &'index Path,
}

impl<'index> AttributeSource<'index> {
	fn digest(&mut self, folder: &'index [u8]) -> u64 {
		if let Some(known) = self.digest_map.get(folder) {
			return *known;
		}
		let above = if folder.is_empty() {
			0
		} else {
			self.digest(parent(folder))
		};
		let name = path_of(folder).join(ATTRIBUTE_FILE);
		let place = self.root.join(&name);
		let in_index = self
			.index
			.find(name.as_os_str().as_encoded_bytes())
			.map(|file| file.entry.id);
		self.has_file_only_in_index |= in_index.is_some() && !place.is_file();
		let mut hasher = DefaultHasher::new();
		(above, content_digest(&place), in_index).hash(&mut hasher);
		let digest = hasher.finish();
		let _: Option<u64> = self.digest_map.insert(folder, digest);
		digest
	}

	pub(crate) fn digest_above(&mut self, file: &'index [u8]) -> u64 {
		self.digest(parent(file))
	}

	pub(crate) const fn has_file_only_in_index(&self) -> bool {
		self.has_file_only_in_index
	}

	pub(crate) fn new(root: &'index Path, index: &'index IndexFile) -> Self {
		Self {
			digest_map: HashMap::new(),
			has_file_only_in_index: false,
			index,
			root,
		}
	}
}
