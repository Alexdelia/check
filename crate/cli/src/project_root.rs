use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use setting::{FILE_NAME, Project, load};
use tree::Git;
use ui::prose;

use crate::failure::Failure;
use crate::process_host::ProcessHost;

#[derive(Debug)]
pub(crate) struct ProjectRoot {
	pub git: Option<Git<'static>>,
	pub path: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingSource {
	Commit(String),
	Index,
	#[default]
	Worktree,
}

impl ProjectRoot {
	fn commit_prefix(&self, revision: &str) -> Result<String, Failure> {
		let unknown = || Failure::usage(format!("no commit is named '{revision}'"));
		let git = self.git.as_ref().ok_or_else(unknown)?;
		let commit = git.commit(revision)?.ok_or_else(unknown)?;
		Ok(format!("{commit}:"))
	}

	pub(crate) fn find(host: &ProcessHost) -> Result<Self, Failure> {
		let start = &host.caller.directory;
		let Some(git) = Git::discover(host.capture, start)? else {
			let folder = start
				.ancestors()
				.find(|folder| folder.join(FILE_NAME).is_file());
			return Ok(Self {
				git: None,
				path: folder.unwrap_or(start).to_path_buf(),
			});
		};
		let root = git.root().map(Path::to_path_buf).ok_or_else(|| {
			Failure::usage("no worktree here").with_help(prose!("run check in a checkout"))
		})?;
		Ok(Self {
			git: Some(git),
			path: root,
		})
	}

	pub(crate) fn inside(&self, directory: &Path, given: &Path) -> Result<PathBuf, Failure> {
		let outside = || {
			Failure::usage(format!(
				"'{given}' is outside of {root}",
				given = given.display(),
				root = self.path.display()
			))
		};
		if given.as_os_str().is_empty() {
			return Err(Failure::usage("--file is given an empty path"));
		}
		let whole = resolved(&directory.join(given)).ok_or_else(outside)?;
		if let Ok(relative) = whole.strip_prefix(&self.path) {
			return Ok(relative.to_path_buf());
		}
		let real_root = fs::canonicalize(&self.path).unwrap_or_else(|_| self.path.clone());
		let real_directory =
			fs::canonicalize(directory).unwrap_or_else(|_| directory.to_path_buf());
		resolved(&real_directory.join(given))
			.and_then(|path| {
				with_real_folder(&path)
					.strip_prefix(&real_root)
					.map(Path::to_path_buf)
					.ok()
			})
			.ok_or_else(outside)
	}

	pub(crate) fn setting(&self, source: &SettingSource) -> Result<Project, Failure> {
		let prefix = match source {
			SettingSource::Commit(revision) => Some(self.commit_prefix(revision)?),
			SettingSource::Index => Some(":".to_owned()),
			SettingSource::Worktree => None,
		};
		let read = |path: &Path| match (&prefix, &self.git) {
			(Some(start), Some(git)) => stored_text(git, start, path),
			_ => disk_text(&self.path.join(path)),
		};
		Ok(load(Path::new(FILE_NAME), &read)?)
	}
}

fn disk_text(path: &Path) -> io::Result<Option<String>> {
	match fs::read_to_string(path) {
		Ok(text) => Ok(Some(text)),
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
		Err(error) => Err(error),
	}
}

fn resolved(path: &Path) -> Option<PathBuf> {
	let mut whole = PathBuf::new();
	for component in path.components() {
		match component {
			Component::CurDir => {}
			Component::ParentDir => {
				if !whole.pop() {
					return None;
				}
			}
			Component::Normal(_) | Component::Prefix(_) | Component::RootDir => {
				whole.push(component);
			}
		}
	}
	Some(whole)
}

fn stored_text(git: &Git<'_>, prefix: &str, path: &Path) -> io::Result<Option<String>> {
	let Some(name) = path.to_str() else {
		return Ok(None);
	};
	let object = format!("{prefix}{name}");
	let Ok(captured) = git.call(&["cat-file", "blob", &object]) else {
		return Ok(None);
	};
	String::from_utf8(captured.stdout)
		.map(Some)
		.map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
}

fn with_real_folder(path: &Path) -> PathBuf {
	path.ancestors()
		.skip(1)
		.find_map(|folder| {
			let real = fs::canonicalize(folder).ok()?;
			let rest = path.strip_prefix(folder).ok()?;
			Some(real.join(rest))
		})
		.unwrap_or_else(|| path.to_path_buf())
}
