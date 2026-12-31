use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::disk_file::DiskFile;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OutwardInput {
	pub above_set: BTreeSet<PathBuf>,
	pub path_set: BTreeSet<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutwardDifference {
	Lost(PathBuf),
	Seen(PathBuf),
}

#[derive(Debug, Eq, PartialEq)]
enum Found {
	Absent,
	File(String),
	Folder,
}

struct Above {
	path: PathBuf,
	shown: PathBuf,
	text: String,
}

impl Found {
	fn at(disk: &DiskFile, path: &Path) -> io::Result<Self> {
		Ok(match disk.value(path)? {
			Some(text) => Self::File(text),
			None if fs::metadata(path).is_ok() => Self::Folder,
			None => Self::Absent,
		})
	}
}

impl OutwardInput {
	fn above_difference(
		disk: &DiskFile,
		(worktree, place): (&Path, &Path),
		name: &Path,
		is_known: &dyn Fn(&Path) -> bool,
	) -> io::Result<Option<OutwardDifference>> {
		let known_list = above_list(disk, worktree, name, is_known)?;
		let seen_list = above_list(disk, place, name, is_known)?;
		let is_same = known_list
			.iter()
			.map(|above| &above.text)
			.eq(seen_list.iter().map(|above| &above.text));
		if is_same {
			return Ok(None);
		}
		let holds = |list: &[Above], text: &str| list.iter().any(|above| above.text == text);
		let lost = known_list
			.iter()
			.find(|above| !holds(&seen_list, &above.text))
			.map(|above| OutwardDifference::Lost(above.shown.clone()));
		let seen = seen_list
			.iter()
			.find(|above| !holds(&known_list, &above.text))
			.or_else(|| seen_list.first())
			.map(|above| OutwardDifference::Seen(above.path.clone()));
		Ok(lost.or(seen))
	}

	pub(crate) fn difference(
		&self,
		worktree: &Path,
		place: &Path,
		is_known: &dyn Fn(&Path) -> bool,
	) -> io::Result<Option<OutwardDifference>> {
		let disk = DiskFile::default();
		for name in &self.above_set {
			let found = Self::above_difference(&disk, (worktree, place), name, is_known)?;
			if found.is_some() {
				return Ok(found);
			}
		}
		for path in &self.path_set {
			let known = Found::at(&disk, &worktree.join(path))?;
			let seen = Found::at(&disk, &place.join(path))?;
			if known == seen && known != Found::Folder {
				continue;
			}
			return Ok(Some(if known == Found::Absent {
				OutwardDifference::Seen(place.join(path))
			} else {
				OutwardDifference::Lost(path.clone())
			}));
		}
		Ok(None)
	}
}

fn above_list(
	disk: &DiskFile,
	root: &Path,
	name: &Path,
	is_known: &dyn Fn(&Path) -> bool,
) -> io::Result<Vec<Above>> {
	let mut found_list = Vec::new();
	let mut step = PathBuf::new();
	for folder in root.ancestors().skip(1) {
		step.push("..");
		let path = folder.join(name);
		if is_known(&path) {
			continue;
		}
		if let Some(text) = disk.value(&path)? {
			found_list.push(Above {
				path,
				shown: step.join(name),
				text,
			});
		}
	}
	Ok(found_list)
}
