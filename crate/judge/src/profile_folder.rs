use std::fs::{self, DirEntry, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use once::Key;
use tempfile::Builder;

const EXTENSION: &str = "profdata";
const SHARD_LENGTH: usize = 2;
const TEMPORARY_PREFIX: &str = ".temporary-";

#[derive(Clone, Copy, Debug)]
pub(crate) struct ProfileFolder<'folder>(pub &'folder Path);

impl ProfileFolder<'_> {
	pub(crate) fn find(self, key: &Key, now: SystemTime) -> Option<PathBuf> {
		let path = self.shard(key).join(file_name(key));
		let metadata = path.metadata().ok().filter(fs::Metadata::is_file)?;
		if metadata.modified().is_ok_and(|modified| modified < now) {
			let _: Option<()> = touch(&path, now).ok();
		}
		Some(path)
	}

	pub(crate) fn keep(self, key: &Key, profile: &Path, now: SystemTime) -> io::Result<()> {
		let shard = self.shard(key);
		fs::create_dir_all(&shard)?;
		let mut temporary = Builder::new()
			.prefix(TEMPORARY_PREFIX)
			.tempfile_in(&shard)?;
		let _: u64 = io::copy(&mut File::open(profile)?, &mut temporary)?;
		temporary.as_file().set_modified(now)?;
		temporary
			.persist(shard.join(file_name(key)))
			.map(drop)
			.map_err(io::Error::from)
	}

	fn shard(self, key: &Key) -> PathBuf {
		let shard: String = key.to_string().chars().take(SHARD_LENGTH).collect();
		self.0.join(shard)
	}
}

pub fn sweep(folder: &Path, older_than: SystemTime) {
	for shard in entry_list(folder).iter().filter(|entry| is_shard(entry)) {
		for entry in entry_list(&shard.path()) {
			if is_ours(&entry) && is_older(&entry, older_than) {
				let _: Option<()> = fs::remove_file(entry.path()).ok();
			}
		}
	}
}

fn entry_list(folder: &Path) -> Vec<DirEntry> {
	fs::read_dir(folder)
		.into_iter()
		.flatten()
		.flatten()
		.collect()
}

fn file_name(key: &Key) -> String {
	format!("{key}.{EXTENSION}")
}

fn is_older(entry: &DirEntry, limit: SystemTime) -> bool {
	entry
		.metadata()
		.and_then(|metadata| metadata.modified())
		.is_ok_and(|modified| modified < limit)
}

fn is_ours(entry: &DirEntry) -> bool {
	let name = entry.file_name();
	entry.file_type().is_ok_and(|kind| kind.is_file())
		&& (Path::new(&name)
			.extension()
			.is_some_and(|extension| extension == EXTENSION)
			|| name.to_string_lossy().starts_with(TEMPORARY_PREFIX))
}

fn is_shard(entry: &DirEntry) -> bool {
	let name = entry.file_name();
	entry.file_type().is_ok_and(|kind| kind.is_dir())
		&& name.len() == SHARD_LENGTH
		&& name
			.to_string_lossy()
			.chars()
			.all(|character| character.is_ascii_hexdigit())
}

fn touch(path: &Path, now: SystemTime) -> io::Result<()> {
	File::options().append(true).open(path)?.set_modified(now)
}
