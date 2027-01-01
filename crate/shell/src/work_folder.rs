use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File};
use std::io::{self, ErrorKind, Read as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use capture::Captured;

use crate::ShellRequest;
use crate::environment_word::PRIVATE_FILE_MODE;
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
	printed: File,
	temporary: PathBuf,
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
		let path = KeyFile::of(request).temporary();
		let temporary = if request.origin.is_command() {
			path.join("temporary")
		} else {
			path.clone()
		};
		private_folder(&path)?;
		private_folder(&temporary)?;
		let work = Self {
			printed: nameable_file(&environment_in(&path))?,
			path,
			temporary,
		};
		fs::create_dir_all(work.hook())?;
		if !is_git(request.root) {
			create_repository(&work.git())?;
		}
		Ok(work)
	}

	pub(crate) fn environment(&self) -> PathBuf {
		environment_in(&self.path)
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

	#[cfg(test)]
	pub(crate) fn path(&self) -> &Path {
		&self.path
	}

	pub(crate) fn printed(&self) -> Option<Vec<u8>> {
		if self.environment().exists() {
			return None;
		}
		let mut text = Vec::new();
		let _: usize = (&self.printed).read_to_end(&mut text).ok()?;
		Some(text)
	}

	pub(crate) fn temporary(&self) -> &Path {
		&self.temporary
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

fn environment_in(folder: &Path) -> PathBuf {
	folder.join("environment")
}

fn nameable_file(path: &Path) -> io::Result<File> {
	absent(fs::remove_file(path))?;
	File::options()
		.create_new(true)
		.mode(PRIVATE_FILE_MODE)
		.read(true)
		.write(true)
		.open(path)
}

fn private_folder(path: &Path) -> io::Result<()> {
	DirBuilder::new()
		.mode(PRIVATE_FOLDER_MODE)
		.recursive(true)
		.create(path)
}

fn create_repository(folder: &Path) -> io::Result<()> {
	fs::create_dir_all(folder.join("objects"))?;
	fs::create_dir_all(folder.join("refs"))?;
	fs::write(folder.join("config"), REPOSITORY_CONFIG)?;
	fs::write(folder.join("HEAD"), REPOSITORY_HEAD)
}
