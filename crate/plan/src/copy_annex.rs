use std::path::{Path, PathBuf};

use trace::Annex;
use workspace::above_level_list;

const EXCLUDE_FILE: &str = ".git/info/exclude";

#[derive(Clone, Debug, Default)]
pub(crate) struct CopyAnnex {
	pub environment_list: Vec<PathBuf>,
	pub exclude_file: Option<PathBuf>,
	pub worktree: PathBuf,
}

impl CopyAnnex {
	pub(crate) fn at(&self, place: &Path, copied_list: &[(PathBuf, PathBuf)]) -> Annex {
		let name_list: Vec<PathBuf> = self.name_list();
		let environment_list = name_list
			.iter()
			.map(|name| (place.join(name), self.worktree.join(name)));
		let exclude = self
			.exclude_file
			.iter()
			.map(|file| (place.join(EXCLUDE_FILE), file.clone()));
		Annex {
			above_list: above_level_list(place, &self.worktree)
				.into_iter()
				.map(|(copy, origin)| (copy.to_path_buf(), origin.to_path_buf()))
				.collect(),
			folder_list: name_list
				.iter()
				.cloned()
				.chain([PathBuf::from(EXCLUDE_FILE)])
				.collect(),
			moved_list: copied_list
				.iter()
				.cloned()
				.chain(environment_list)
				.chain(exclude)
				.collect(),
			origin: self.worktree.clone(),
			place: place.to_path_buf(),
		}
	}

	pub(crate) fn name_list(&self) -> Vec<PathBuf> {
		self.environment_list
			.iter()
			.filter_map(|folder| folder.strip_prefix(&self.worktree).ok())
			.filter(|name| !name.as_os_str().is_empty())
			.map(Path::to_path_buf)
			.collect()
	}
}
