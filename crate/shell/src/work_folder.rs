use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::process;

use capture::Captured;

use crate::ShellRequest;
use crate::git_folder::{GitFolder, is_git};
use crate::key_file::KeyFile;
use crate::shell_call::TEMPORARY_VARIABLE;
use crate::spelling::path_spelling_list;

const PRIVATE_FOLDER_MODE: u32 = 0o700;
const REPOSITORY_CONFIG: &str = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n";
const REPOSITORY_HEAD: &str = "ref: refs/heads/main\n";

#[derive(Debug)]
pub(crate) struct WorkFolder {
	path: PathBuf,
}

impl WorkFolder {
	pub(crate) fn captured(&self, bash: Captured) -> Captured {
		Captured {
			code: bash.code,
			stderr: [bash.stderr, content(&self.error())].concat(),
			stdout: [bash.stdout, content(&self.output())].concat(),
		}
	}

	pub(crate) fn create(request: &ShellRequest<'_>) -> io::Result<Self> {
		let work = Self {
			path: KeyFile::of(request)
				.temporary()
				.join(process::id().to_string()),
		};
		DirBuilder::new()
			.mode(PRIVATE_FOLDER_MODE)
			.recursive(true)
			.create(&work.path)?;
		absent(fs::remove_file(work.environment()))?;
		fs::create_dir_all(work.hook())?;
		if !is_git(request.root) {
			create_repository(&work.git())?;
		}
		Ok(work)
	}

	pub(crate) fn environment(&self) -> PathBuf {
		self.path.join("environment")
	}

	pub(crate) fn error(&self) -> PathBuf {
		self.path.join("error")
	}

	pub(crate) fn git(&self) -> PathBuf {
		self.path.join("git")
	}

	pub(crate) fn git_folder(&self, root: &Path) -> GitFolder {
		if is_git(root) {
			GitFolder::of(root)
		} else {
			GitFolder::plain(self.git())
		}
	}

	pub(crate) fn hook(&self) -> PathBuf {
		self.path.join("hook")
	}

	pub(crate) fn hook_list(&self) -> Vec<PathBuf> {
		path_spelling_list(&self.hook())
	}

	pub(crate) fn output(&self) -> PathBuf {
		self.path.join("output")
	}

	pub(crate) fn path(&self) -> &Path {
		&self.path
	}

	pub(crate) fn temporary_list(&self, shell: &BTreeMap<OsString, OsString>) -> Vec<PathBuf> {
		let own_list = path_spelling_list(&self.path);
		let shell_folder = shell
			.get(OsStr::new(TEMPORARY_VARIABLE))
			.map(PathBuf::from)
			.filter(|folder| own_list.iter().any(|own| folder.starts_with(own)));
		own_list.into_iter().chain(shell_folder).collect()
	}
}

fn absent(removed: io::Result<()>) -> io::Result<()> {
	match removed {
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
		other => other,
	}
}

fn content(path: &Path) -> Vec<u8> {
	fs::read(path).unwrap_or_default()
}

fn create_repository(folder: &Path) -> io::Result<()> {
	fs::create_dir_all(folder.join("objects"))?;
	fs::create_dir_all(folder.join("refs"))?;
	fs::write(folder.join("config"), REPOSITORY_CONFIG)?;
	fs::write(folder.join("HEAD"), REPOSITORY_HEAD)
}
