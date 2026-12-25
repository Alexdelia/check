use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use policy::is_binary;
use tree::{Entry, ObjectId};

use crate::survey::Survey;

#[derive(Debug, Default)]
pub(crate) struct BinaryFile {
	known_map: Mutex<HashMap<ObjectId, bool>>,
}

impl BinaryFile {
	pub(crate) fn flag_list(
		&self,
		survey: &Survey<'_>,
		file_list: &[(&Path, &Entry)],
	) -> Vec<bool> {
		let unknown_list: Vec<(&Path, &Entry)> = file_list
			.iter()
			.copied()
			.filter(|(_, entry)| self.known(entry).is_none())
			.collect();
		for ((_, entry), content) in unknown_list.iter().zip(survey.content_list(&unknown_list)) {
			if let Ok(byte_list) = content {
				self.keep(entry, is_binary(&byte_list));
			}
		}
		file_list
			.iter()
			.map(|(_, entry)| self.known(entry).unwrap_or(false))
			.collect()
	}

	fn keep(&self, entry: &Entry, flag: bool) {
		let _: Option<bool> = self
			.known_map
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.insert(entry.id, flag);
	}

	fn known(&self, entry: &Entry) -> Option<bool> {
		self.known_map
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.get(&entry.id)
			.copied()
	}
}
