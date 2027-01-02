use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use once::{ContentHash, Key, KeyEncoder};
use verdict::OutsideInput;

use crate::outward_input::OutwardInput;
use crate::path_text::path_text;
use crate::project_value::ProjectValue;

const DOMAIN: &str = "check identity";
pub(crate) const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Default)]
pub(crate) struct PartDraft {
	pub folder_set: BTreeSet<PathBuf>,
	pub ignored_set: BTreeSet<PathBuf>,
	pub missing_file: Option<String>,
	pub outside: OutsideInput,
	pub outward: OutwardInput,
	pub part_map: BTreeMap<String, String>,
	pub path_set: BTreeSet<PathBuf>,
	pub promised_map: BTreeMap<String, String>,
	pub reads_history: bool,
	pub unkeyed: Option<PathBuf>,
}

impl PartDraft {
	pub(crate) fn add(&mut self, name: impl Into<String>, text: impl Into<String>) {
		drop(self.part_map.insert(name.into(), text.into()));
	}

	pub(crate) fn add_hash(&mut self, name: impl Into<String>, text: &str) {
		self.add(name, ContentHash::of(text.as_bytes()).to_string());
	}

	pub(crate) fn add_value(&mut self, kind: &str, path: &Path, value: ProjectValue) {
		let name = part_name(kind, path);
		if value.is_outside {
			self.outside.insert(name.clone(), value.is_disk_only);
		}
		self.add(name, value.text);
		self.folder_set.extend(value.folder);
		self.path_set.extend(value.path_list);
		self.ignored_set.extend(value.disk_path);
		self.leave_unkeyed(value.unkeyed);
	}

	pub(crate) fn key(&self) -> Key {
		let mut encoder = KeyEncoder::new(DOMAIN, FORMAT_VERSION);
		for (name, text) in &self.part_map {
			encoder.push_text(name);
			encoder.push_text(text);
		}
		encoder.key()
	}

	pub(crate) fn leave_to_the_trace(&mut self, name: &str) {
		if let Some(text) = self.part_map.remove(name) {
			drop(self.promised_map.insert(name.to_owned(), text));
		}
	}

	pub(crate) fn leave_unkeyed(&mut self, path: Option<PathBuf>) {
		self.unkeyed = self.unkeyed.take().or(path);
	}

	pub(crate) fn miss(&mut self, path: &str) {
		let _: &mut String = self.missing_file.get_or_insert_with(|| path.to_owned());
	}
}

pub(crate) fn part_name(kind: &str, path: &Path) -> String {
	format!("{kind} {path}", path = path_text(path))
}
