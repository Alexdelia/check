use std::collections::{HashMap, HashSet};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use policy::folded_name;

use crate::survey::Survey;

pub(crate) struct TwinPath<'survey> {
	spelling_map: HashMap<Vec<u8>, Vec<&'survey Path>>,
}

impl<'survey> TwinPath<'survey> {
	pub(crate) fn among(survey: &Survey<'survey>, path_list: &[&Path]) -> Self {
		let asked_set: HashSet<Vec<u8>> = path_list
			.iter()
			.flat_map(|path| place_list(path))
			.map(folded_name)
			.collect();
		let mut spelling_map: HashMap<Vec<u8>, Vec<&Path>> = HashMap::new();
		let folder_list = survey.folder_list.iter().map(|folder| folder.path);
		for path in survey
			.file_list
			.iter()
			.map(|file| file.path)
			.chain(folder_list)
		{
			let folded = folded_name(path);
			if asked_set.contains(&folded) {
				spelling_map.entry(folded).or_default().push(path);
			}
		}
		Self { spelling_map }
	}

	pub(crate) fn of(&self, path: &Path) -> Option<PathBuf> {
		place_list(path)
			.filter_map(|place| {
				self.spelling_map
					.get(&folded_name(place))?
					.iter()
					.filter(|other| **other != place)
					.min_by_key(|other| other.as_os_str().as_bytes())
			})
			.last()
			.map(|other| other.to_path_buf())
	}
}

fn place_list(path: &Path) -> impl Iterator<Item = &Path> {
	path.ancestors()
		.filter(|place| !place.as_os_str().is_empty())
}
