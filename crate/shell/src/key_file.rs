use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use lockfile::LockFile;

use crate::ShellRequest;

pub(crate) const ENVIRONMENT: &str = "json";
pub(crate) const KEPT: &str = "kept";
pub(crate) const LOCK: &str = "lock";

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyFile<'request> {
	directory: &'request Path,
	key: &'request str,
}

impl<'request> KeyFile<'request> {
	pub(crate) fn draft(&self) -> PathBuf {
		self.path("draft")
	}

	pub(crate) fn environment(&self) -> PathBuf {
		self.path(ENVIRONMENT)
	}

	fn generation_list(&self) -> Vec<PathBuf> {
		let generation = format!("{key}.profile-", key = self.key);
		name_list(self.directory)
			.iter()
			.filter(|name| name.starts_with(&generation) && name.ends_with("-link"))
			.map(|name| self.directory.join(name))
			.collect()
	}

	pub(crate) fn has_profile(&self) -> bool {
		fs::symlink_metadata(self.profile()).is_ok()
	}

	pub(crate) fn is_kept(&self) -> bool {
		self.kept().exists()
	}

	pub(crate) fn keep_profile(&self) {
		let current = fs::read_link(self.profile()).ok();
		self.generation_list()
			.iter()
			.filter(|link| link.file_name() != current.as_ref().and_then(|name| name.file_name()))
			.for_each(|link| removed(fs::remove_file(link)));
		removed(fs::write(self.kept(), ""));
	}

	pub(crate) fn kept(&self) -> PathBuf {
		self.path(KEPT)
	}

	pub(crate) fn lock(&self) -> PathBuf {
		self.path(LOCK)
	}

	pub(crate) const fn new(directory: &'request Path, key: &'request str) -> Self {
		Self { directory, key }
	}

	pub(crate) const fn of(request: &ShellRequest<'request>) -> Self {
		Self::new(request.directory, request.key)
	}

	fn path(&self, extension: &str) -> PathBuf {
		self.directory
			.join(format!("{key}.{extension}", key = self.key))
	}

	pub(crate) fn profile(&self) -> PathBuf {
		self.path("profile")
	}

	pub(crate) fn remove_profile(&self) {
		self.generation_list()
			.iter()
			.chain([&self.profile()])
			.for_each(|link| removed(fs::remove_file(link)));
	}

	pub(crate) fn remove_profile_name(&self) {
		removed(fs::remove_file(self.profile()));
	}

	pub(crate) fn remove_temporary(&self) {
		removed(fs::remove_dir_all(self.temporary()));
	}

	pub(crate) fn remove_unfinished(&self) {
		removed(fs::remove_file(self.draft()));
		self.remove_profile();
	}

	pub(crate) fn remove_unused(&self) {
		let lock_path = self.lock();
		if let Ok(Some(lock)) = LockFile::try_exclusive(&lock_path) {
			removed(fs::remove_file(self.environment()));
			removed(fs::remove_file(self.kept()));
			self.remove_unfinished();
			self.remove_temporary();
			drop(lock);
			let _: Option<bool> = LockFile::remove_if_free(&lock_path).ok();
		}
	}

	pub(crate) fn temporary(&self) -> PathBuf {
		self.path("tmp")
	}
}

pub(crate) fn name_list(directory: &Path) -> Vec<String> {
	fs::read_dir(directory)
		.into_iter()
		.flatten()
		.filter_map(Result::ok)
		.filter_map(|entry| entry.file_name().into_string().ok())
		.collect()
}

fn removed(result: io::Result<()>) {
	let _: Option<()> = result.ok();
}
