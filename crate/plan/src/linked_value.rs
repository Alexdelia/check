use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use tree::{Entry, EntryKind};
use verdict::OutsideInput;

use crate::part_draft::part_name;
use crate::project_value::{ProjectValue, Reach};
use crate::survey::Survey;

const LINK: &str = "link";

pub(crate) type LinkText = HashMap<PathBuf, io::Result<Vec<u8>>>;

#[derive(Debug, Default)]
pub(crate) struct LinkedValue {
	value_map: HashMap<usize, ProjectValue>,
}

impl LinkedValue {
	pub(crate) fn add_outside(&self, position: usize, link: &Path, outside: &mut OutsideInput) {
		if let Some(value) = self
			.value_map
			.get(&position)
			.filter(|value| value.is_outside)
		{
			outside.insert(part_name(LINK, link), value.is_disk_only);
		}
	}

	pub(crate) fn folder(&self, position: usize) -> Option<PathBuf> {
		self.value_map.get(&position)?.folder.clone()
	}

	pub(crate) fn follows(&self, position: usize, path: &Path) -> bool {
		self.value_map.get(&position).is_some_and(|value| {
			value.path_list.iter().any(|followed| followed == path)
				|| value
					.folder
					.as_ref()
					.is_some_and(|folder| path.starts_with(folder))
		})
	}

	pub(crate) fn of(survey: &Survey<'_>) -> io::Result<Self> {
		let mut value_map = HashMap::new();
		for (position, file) in survey.file_list.iter().enumerate() {
			if file.entry.kind == EntryKind::Symlink
				&& let Some(value) = ProjectValue::find(survey, file.path, Reach::Listing)?
			{
				drop(value_map.insert(position, value));
			}
		}
		Ok(Self { value_map })
	}

	pub(crate) fn path_list(&self, position: usize) -> &[PathBuf] {
		self.value_map
			.get(&position)
			.map_or(&[], |value| &value.path_list)
	}

	pub(crate) fn text(&self, position: usize) -> Option<&str> {
		self.value_map
			.get(&position)
			.map(|value| value.text.as_str())
	}

	pub(crate) fn unkeyed(&self, position: usize) -> Option<PathBuf> {
		self.value_map.get(&position)?.unkeyed.clone()
	}

	pub(crate) fn wants_folder(&self, position: usize) -> bool {
		self.value_map
			.get(&position)
			.is_some_and(|value| value.wants_folder)
	}
}

pub(crate) fn link_text(survey: &Survey<'_>) -> LinkText {
	let link_list: Vec<(&Path, &Entry)> = survey
		.file_list
		.iter()
		.filter(|file| file.entry.kind == EntryKind::Symlink)
		.map(|file| (file.path, file.entry))
		.collect();
	link_list
		.iter()
		.map(|(path, _)| path.to_path_buf())
		.zip(survey.content_list(&link_list))
		.collect()
}
