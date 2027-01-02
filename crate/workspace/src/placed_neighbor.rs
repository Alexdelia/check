use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};

use tree::ABOVE_FOLDER;

struct Neighbor {
	climb: usize,
	name: PathBuf,
}

impl Neighbor {
	fn of(path: &Path) -> Option<Self> {
		let mut climb = 0_usize;
		let mut name = PathBuf::new();
		for part in path.components() {
			match part {
				Component::CurDir => {}
				Component::Normal(text) => name.push(text),
				Component::ParentDir => {
					if !name.pop() {
						climb = climb.checked_add(1)?;
					}
				}
				Component::Prefix(_) | Component::RootDir => return None,
			}
		}
		let first = PathBuf::from(name.components().next()?.as_os_str());
		(climb > 0).then_some(Self { climb, name: first })
	}
}

#[must_use]
pub fn above_level_list<'path>(
	copy: &'path Path,
	worktree: &'path Path,
) -> Vec<(&'path Path, &'path Path)> {
	copy.ancestors()
		.skip(1)
		.take_while(|folder| folder.file_name().is_some_and(|name| name == ABOVE_FOLDER))
		.zip(worktree.ancestors().skip(1))
		.collect()
}

pub(crate) fn placed_neighbor_list(
	copy: &Path,
	worktree: &Path,
	path_list: &[PathBuf],
) -> io::Result<()> {
	let level_list = above_level_list(copy, worktree);
	forget_former(copy)?;
	for neighbor in path_list.iter().filter_map(|path| Neighbor::of(path)) {
		let level = neighbor
			.climb
			.checked_sub(1)
			.and_then(|number| level_list.get(number));
		let Some((place, origin)) = level else {
			continue;
		};
		let source = origin.join(&neighbor.name);
		let link = place.join(&neighbor.name);
		let is_free = fs::symlink_metadata(&link).is_err();
		if is_free && fs::symlink_metadata(&source).is_ok() && !copy.starts_with(&source) {
			symlink(source, link)?;
		}
	}
	Ok(())
}

fn forget_former(copy: &Path) -> io::Result<()> {
	let mut way = copy;
	while let Some(folder) = way.parent() {
		if folder.file_name().is_none_or(|name| name != ABOVE_FOLDER) {
			break;
		}
		for entry in fs::read_dir(folder)? {
			let path = entry?.path();
			if path == way {
				continue;
			}
			if fs::symlink_metadata(&path)?.is_dir() {
				fs::remove_dir_all(path)?;
			} else {
				fs::remove_file(path)?;
			}
		}
		way = folder;
	}
	Ok(())
}
