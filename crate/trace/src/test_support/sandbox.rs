use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;

use crate::{Access, Place, RecordedInput, Trace};

pub(crate) struct Sandbox {
	_folder: TempDir,
	ignored_list: Vec<&'static str>,
	top: PathBuf,
	tracked_map: BTreeMap<PathBuf, &'static str>,
}

impl Sandbox {
	pub(crate) fn age(&self, name: &str, second: u64) {
		let time = SystemTime::UNIX_EPOCH
			.checked_add(Duration::from_secs(second))
			.unwrap();
		File::options()
			.write(true)
			.open(self.path(name))
			.unwrap()
			.set_modified(time)
			.unwrap();
	}

	pub(crate) fn difference(&self, recorded: &RecordedInput) -> Option<String> {
		self.with_place(|place| recorded.difference(place))
			.unwrap()
			.map(|path| path.display().to_string())
	}

	pub(crate) fn folder(&self, name: &str) {
		fs::create_dir_all(self.path(name)).unwrap();
	}

	pub(crate) fn ignore(mut self, name: &'static str) -> Self {
		self.ignored_list.push(name);
		self
	}

	pub(crate) fn link(&self, target: &str, name: &str) {
		let _: Option<()> = fs::remove_file(self.path(name)).ok();
		symlink(target, self.path(name)).unwrap();
	}

	pub(crate) fn mode(&self, name: &str, mode: u32) {
		fs::set_permissions(self.path(name), Permissions::from_mode(mode)).unwrap();
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		fs::create_dir_all(top.join("root")).unwrap();
		Self {
			_folder: folder,
			ignored_list: Vec::new(),
			top,
			tracked_map: BTreeMap::new(),
		}
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.top.join("root").join(name)
	}

	pub(crate) fn record(&self, input_list: &[(&str, Access)]) -> RecordedInput {
		self.try_record(input_list, &[]).unwrap()
	}

	pub(crate) fn record_unproven(
		&self,
		input_list: &[(&str, Access)],
		written_list: &[&str],
	) -> RecordedInput {
		let trace = Trace {
			created_set: BTreeSet::new(),
			..self.trace(input_list, written_list)
		};
		self.with_place(|place| RecordedInput::new(&trace, place))
			.unwrap()
	}

	pub(crate) fn record_with_output(
		&self,
		input_list: &[(&str, Access)],
		written_list: &[&str],
	) -> RecordedInput {
		self.try_record(input_list, written_list).unwrap()
	}

	pub(crate) fn remove(&self, name: &str) {
		fs::remove_file(self.path(name)).unwrap();
	}

	pub(crate) fn stored_list(&self, recorded: &RecordedInput) -> Vec<(String, Access)> {
		let top = self.top.display().to_string();
		recorded
			.path_list()
			.map(|(path, access)| (path.display().to_string().replace(&top, "TOP"), access))
			.collect()
	}

	fn trace(&self, input_list: &[(&str, Access)], written_list: &[&str]) -> Trace {
		Trace {
			access_map: input_list
				.iter()
				.map(|(name, access)| (self.path(name), *access))
				.collect(),
			created_set: written_list.iter().map(|name| self.path(name)).collect(),
			written_set: written_list.iter().map(|name| self.path(name)).collect(),
			..Trace::default()
		}
	}

	pub(crate) fn track(&mut self, name: &str, id: &'static str) {
		let _: Option<&str> = self.tracked_map.insert(PathBuf::from(name), id);
	}

	pub(crate) fn try_record(
		&self,
		input_list: &[(&str, Access)],
		written_list: &[&str],
	) -> io::Result<RecordedInput> {
		let trace = self.trace(input_list, written_list);
		self.with_place(|place| RecordedInput::new(&trace, place))
	}

	fn with_place<Output>(&self, act: impl FnOnce(&Place<'_>) -> Output) -> Output {
		let ignored = |path: &Path| {
			self.ignored_list
				.iter()
				.any(|name| path.starts_with(self.path(name)))
		};
		let tracked = |path: &Path| self.tracked_map.get(path).map(|id| (*id).to_owned());
		act(&Place {
			fixed: &|_| false,
			ignored: &ignored,
			root: &self.top.join("root"),
			tracked: &tracked,
		})
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}
