use std::collections::BTreeMap;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use capture::{Call, Capture, Captured};
use environment::Caller;
use tempfile::TempDir;

use crate::disk_listing::disk_listing;
use crate::{
	CacheFolder, FoundSetting, Host, OpenError, OpenRequest, Opening, ProjectPlace, SettingRequest,
	View, open,
};
use tree::{DraftLedger, WorktreeListing};

struct NoGit;

pub(crate) struct PlainFolder {
	folder: TempDir,
}

impl PlainFolder {
	pub(crate) fn file(&self, request: &OpenRequest) -> Result<PathBuf, OpenError> {
		let directory = self.root();
		let place = ProjectPlace::find(&NoGit, &directory, &request.setting)?;
		FoundSetting::file(&place, &directory, request).map(|file| file.path)
	}

	pub(crate) fn found(&self, request: &OpenRequest) -> Result<FoundSetting, OpenError> {
		let directory = self.root();
		let place = ProjectPlace::find(&NoGit, &directory, &request.setting)?;
		FoundSetting::read(&place, &directory, request)
	}

	pub(crate) fn link(&self, name: &str, target: &str) {
		symlink(target, self.path(name)).unwrap();
	}

	pub(crate) fn listing(&self) -> WorktreeListing {
		disk_listing(None, &self.root(), &DraftLedger::new(self.path("draft"))).unwrap()
	}

	pub(crate) fn named_file(&self, setting: &SettingRequest) -> Result<PathBuf, OpenError> {
		let directory = self.root();
		let place = ProjectPlace::around(&NoGit, &directory, setting)?;
		FoundSetting::named_file(&place, &directory, setting).map(|file| file.path)
	}

	pub(crate) fn new(file_list: &[(&str, &str)]) -> Self {
		let folder = Self {
			folder: TempDir::new().unwrap(),
		};
		for (name, text) in file_list {
			folder.write(name, text);
		}
		folder
	}

	pub(crate) fn open(&self, request: &OpenRequest) -> Result<Opening, OpenError> {
		open(
			&Host {
				cache: CacheFolder::new(self.path("cache")),
				caller: &Caller {
					directory: self.root(),
					variable_map: BTreeMap::new(),
					..Caller::default()
				},
				capture: &NoGit,
				has_terminal: false,
				notice: &|_| {},
				pause: &|| Ok(()),
				running: None,
				shell_built_after: None,
				store: Path::new(crate::STORE_FOLDER),
			},
			request,
		)
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.root().join(name)
	}

	pub(crate) fn program(&self, name: &str) -> PathBuf {
		self.write(name, "");
		fs::set_permissions(self.path(name), Permissions::from_mode(0o755)).unwrap();
		self.path(name)
	}

	pub(crate) fn root(&self) -> PathBuf {
		fs::canonicalize(self.folder.path()).unwrap()
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}

impl Capture for NoGit {
	fn run(&self, _call: &Call) -> io::Result<Captured> {
		Ok(Captured {
			code: Some(128),
			stderr: b"fatal: not a git repository (or any of the parent directories): .git"
				.to_vec(),
			stdout: Vec::new(),
		})
	}
}

pub(crate) const fn disk_view<'view>(
	root: &'view Path,
	listing: &'view WorktreeListing,
) -> View<'view> {
	View {
		git: None,
		is_disk: true,
		listing,
		place: root,
		worktree: root,
	}
}
