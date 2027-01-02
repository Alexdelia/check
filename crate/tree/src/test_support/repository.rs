use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use capture::{Call, Capture as _};
use tempfile::TempDir;

use super::IsolatedCapture;
use crate::{Entry, EntryKind, Git, ObjectFormat, ObjectId, Tree};

const WITHOUT_BACKGROUND_WORK: [&str; 2] = ["-c", "maintenance.auto=false"];

#[derive(Debug)]
pub(crate) struct Repository {
	capture: IsolatedCapture,
	place: TempDir,
	root: PathBuf,
}

impl Repository {
	pub(crate) fn answer(&self, argument_list: &[&str]) -> String {
		self.answer_in(&self.root, argument_list)
	}

	pub(crate) fn answer_in(&self, directory: &Path, argument_list: &[&str]) -> String {
		let call = Call::new("git", directory)
			.argument_list(WITHOUT_BACKGROUND_WORK)
			.argument_list(argument_list.iter().copied());
		let captured = self.capture.run(&call).unwrap();
		assert!(
			captured.passed(),
			"git {argument_list:?}: {error}",
			error = captured.error_text()
		);
		captured.text()
	}

	pub(crate) const fn capture(&self) -> &IsolatedCapture {
		&self.capture
	}

	pub(crate) fn commit(&self, message: &str) {
		self.run(&["add", "--all"]);
		self.commit_index(message);
	}

	pub(crate) fn commit_id(&self, message: &str) -> ObjectId {
		self.commit(message);
		self.head()
	}

	pub(crate) fn commit_index(&self, message: &str) {
		self.run(&["commit", "--quiet", "--allow-empty", "--message", message]);
	}

	pub(crate) fn commit_index_id(&self, message: &str) -> ObjectId {
		self.commit_index(message);
		self.head()
	}

	pub(crate) fn fresh_capture(&self) -> IsolatedCapture {
		IsolatedCapture::new(self.place.path().to_path_buf())
	}

	pub(crate) fn git(&self) -> Git<'_> {
		Git::discover(&self.capture, &self.root).unwrap().unwrap()
	}

	pub(crate) fn git_folder_content(&self) -> BTreeMap<PathBuf, Vec<u8>> {
		folder_content(&self.path(".git"))
	}

	pub(crate) fn head(&self) -> ObjectId {
		ObjectId::parse(self.answer(&["rev-parse", "HEAD"]).as_bytes()).unwrap()
	}

	pub(crate) fn new() -> Self {
		Self::with_format("sha1")
	}

	pub(crate) fn outside(&self, name: &str) -> PathBuf {
		self.place.path().canonicalize().unwrap().join(name)
	}

	pub(crate) fn path(&self, path: &str) -> PathBuf {
		self.root.join(path)
	}

	pub(crate) fn root(&self) -> &Path {
		&self.root
	}

	pub(crate) fn run(&self, argument_list: &[&str]) {
		self.run_in(&self.root, argument_list);
	}

	pub(crate) fn run_in(&self, directory: &Path, argument_list: &[&str]) {
		drop(self.answer_in(directory, argument_list));
	}

	pub(crate) fn set_mode(&self, path: &str, mode: u32) {
		fs::set_permissions(self.path(path), fs::Permissions::from_mode(mode)).unwrap();
	}

	pub(crate) fn track(&self, name: &str, commit: &ObjectId) {
		self.run(&[
			"update-ref",
			&format!("refs/remotes/{name}"),
			&commit.to_string(),
		]);
	}

	pub(crate) fn with_format(format: &str) -> Self {
		let place = TempDir::new().unwrap();
		let root = place.path().canonicalize().unwrap().join("work");
		fs::create_dir_all(&root).unwrap();
		let repository = Self {
			capture: IsolatedCapture::new(place.path().to_path_buf()),
			place,
			root,
		};
		repository.run(&[
			"init",
			"--quiet",
			"--initial-branch=main",
			&format!("--object-format={format}"),
		]);
		repository
	}

	pub(crate) fn with_user_config() -> Self {
		let mut repository = Self::new();
		repository.capture = repository.fresh_capture().with_user_config();
		repository
	}

	pub(crate) fn worktree_tree(&self) -> Tree {
		self.git().worktree_tree().unwrap().tree
	}

	pub(crate) fn write(&self, path: &str, content: &str) {
		let absolute = self.path(path);
		fs::create_dir_all(absolute.parent().unwrap()).unwrap();
		fs::write(absolute, content).unwrap();
	}
}

pub(crate) fn file(content: &str) -> Entry {
	Entry {
		id: ObjectId::of_blob(ObjectFormat::Sha1, content.as_bytes()),
		kind: EntryKind::File,
	}
}

pub(crate) fn folder_content(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
	let mut content_map = BTreeMap::new();
	let mut folder_list = vec![folder.to_path_buf()];
	while let Some(known) = folder_list.pop() {
		for entry in fs::read_dir(known).unwrap() {
			let path = entry.unwrap().path();
			if path.is_dir() {
				folder_list.push(path);
			} else {
				let content = fs::read(&path).unwrap();
				let name = path.strip_prefix(folder).unwrap().to_path_buf();
				drop(content_map.insert(name, content));
			}
		}
	}
	content_map
}

pub(crate) fn tree_of(file_list: &[(&str, Entry)]) -> Tree {
	Tree::from_entry_list(
		file_list
			.iter()
			.map(|located| (PathBuf::from(located.0), located.1))
			.collect(),
	)
}
