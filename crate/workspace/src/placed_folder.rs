use std::fs::{self, DirEntry};
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};

const IGNORE_ALL: &str = "*\n";
const IGNORE_FILE: &str = ".gitignore";

pub(crate) fn placed_folder(source: &Path, copy: &Path) -> io::Result<()> {
	let real = fs::canonicalize(source)?;
	fs::create_dir_all(copy)?;
	for entry in fs::read_dir(&real)? {
		place_entry(&entry?, copy)?;
	}
	let ignore = copy.join(IGNORE_FILE);
	if fs::symlink_metadata(&ignore).is_err() {
		fs::write(ignore, IGNORE_ALL)?;
	}
	Ok(())
}

fn place_entry(entry: &DirEntry, copy: &Path) -> io::Result<()> {
	let source = entry.path();
	let place = copy.join(entry.file_name());
	let kind = entry.metadata()?;
	if kind.is_symlink() {
		symlink(placed_target(&source)?, place)
	} else if kind.is_dir() {
		symlink(source, place)
	} else if kind.is_file() {
		fs::copy(source, place).map(drop)
	} else {
		Ok(())
	}
}

fn placed_target(link: &Path) -> io::Result<PathBuf> {
	let target = fs::read_link(link)?;
	let stays_inside = target
		.components()
		.all(|part| matches!(part, Component::CurDir | Component::Normal(_)));
	Ok(if target.is_absolute() || stays_inside {
		target
	} else {
		link.parent()
			.map_or_else(|| target.clone(), |folder| folder.join(&target))
	})
}
