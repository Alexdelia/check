use std::fs::{self, File, FileTimes};
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use crate::SeedReport;

pub(crate) fn copy_file(from: &Path, to: &Path) -> io::Result<u64> {
	let modified = fs::metadata(from)?.modified()?;
	let size = fs::copy(from, to)?;
	File::open(to)?.set_times(FileTimes::new().set_modified(modified))?;
	Ok(size)
}

pub(crate) fn copy_folder(from: &Path, to: &Path) -> io::Result<SeedReport> {
	fs::create_dir_all(to)?;
	let mut report = SeedReport::default();
	for path in entry_list(from)? {
		let Some(name) = path.file_name() else {
			continue;
		};
		let target = to.join(name);
		let kind = fs::symlink_metadata(&path)?.file_type();
		let copied = if kind.is_dir() {
			copy_folder(&path, &target)?
		} else if kind.is_symlink() {
			symlink(fs::read_link(&path)?, &target)?;
			SeedReport::default()
		} else {
			SeedReport {
				byte: copy_file(&path, &target)?,
				file: 1,
				..SeedReport::default()
			}
		};
		report = report.with(copied);
	}
	Ok(report)
}

pub(crate) fn entry_list(folder: &Path) -> io::Result<Vec<PathBuf>> {
	let mut entry_list = fs::read_dir(folder)?
		.map(|entry| entry.map(|found| found.path()))
		.collect::<io::Result<Vec<_>>>()?;
	entry_list.sort();
	Ok(entry_list)
}
