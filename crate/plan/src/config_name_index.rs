use std::collections::{BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::Path;

use crate::parallel;
use crate::survey::Survey;

#[derive(Debug, Default)]
pub(crate) struct ConfigNameIndex {
	folder_map: HashMap<OsString, BTreeSet<usize>>,
	unlisted_set: BTreeSet<usize>,
}

impl ConfigNameIndex {
	fn add(&mut self, name: &OsStr, folder: usize) {
		if let Some(folder_set) = self.folder_map.get_mut(name) {
			let _: bool = folder_set.insert(folder);
		} else {
			drop(
				self.folder_map
					.insert(name.to_os_string(), BTreeSet::from([folder])),
			);
		}
	}

	pub(crate) fn folder_list(&self, config_name: &Path) -> Vec<usize> {
		let holding = config_name
			.components()
			.next()
			.and_then(|first| self.folder_map.get(first.as_os_str()));
		holding
			.into_iter()
			.flatten()
			.chain(&self.unlisted_set)
			.copied()
			.collect::<BTreeSet<_>>()
			.into_iter()
			.collect()
	}

	pub(crate) fn of(survey: &Survey<'_>) -> Self {
		let mut index = Self::default();
		for file in &survey.file_list {
			if let Some(name) = file.path.file_name() {
				index.add(name, file.folder);
			}
		}
		for folder in &survey.folder_list {
			if let (Some(parent), Some(name)) = (folder.parent, folder.path.file_name()) {
				index.add(name, parent);
			}
		}
		if survey.view.is_disk {
			index.add_disk(survey);
		}
		index
	}

	fn add_disk(&mut self, survey: &Survey<'_>) {
		let name_table = parallel::map(&survey.folder_list, |folder| {
			name_list(&survey.view.place.join(folder.path))
		});
		for (folder, found) in name_table.into_iter().enumerate() {
			match found {
				Ok(name_list) => {
					for name in name_list {
						self.add(&name, folder);
					}
				}
				Err(_) => {
					let _: bool = self.unlisted_set.insert(folder);
				}
			}
		}
	}
}

fn name_list(folder: &Path) -> io::Result<Vec<OsString>> {
	fs::read_dir(folder)?
		.map(|entry| entry.map(|found| found.file_name()))
		.collect()
}
