use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use environment::needed_program_list;
use setting::{FILE_NAME, Listing, Project, SettingError, load_listed, script_head};

const EXECUTABLE_MASK: u32 = 0o111;
const SHELL_BUILDER: &str = "nix";

#[derive(Clone, Debug, Default)]
pub(crate) struct RepositoryView {
	pub caller_path: Vec<PathBuf>,
	pub path_list: Vec<PathBuf>,
	pub root: PathBuf,
	pub search_path: Vec<PathBuf>,
}

impl RepositoryView {
	fn content(&self, path: &Path) -> Option<Vec<u8>> {
		fs::read(self.root.join(path)).ok()
	}

	pub(crate) fn found_program(&self, name: &str) -> Option<PathBuf> {
		let caller_path = self.caller_path.iter().filter(|_| name == SHELL_BUILDER);
		found_in(self.search_path.iter().chain(caller_path), name)
	}

	fn has_companion(&self, name: &str) -> bool {
		found_in(self.search_path.iter().chain(&self.caller_path), name).is_some()
	}

	pub(crate) fn holds(&self, path: &Path) -> bool {
		self.path_list.iter().any(|known| known == path)
	}

	pub(crate) fn is_executable(&self, path: &Path) -> bool {
		is_program(&self.root.join(path))
	}

	pub(crate) fn loaded(&self, text: &str) -> Result<Project, SettingError> {
		let file = Path::new(FILE_NAME);
		let read = |path: &Path| -> io::Result<Option<String>> {
			Ok(if path == file {
				Some(text.to_owned())
			} else {
				self.text(path)
			})
		};
		let read_list = |wanted: &[&Path]| wanted.iter().map(|path| self.content(path)).collect();
		load_listed(
			file,
			&read,
			&Listing {
				path_list: &self.path_reference_list(),
				read_list: &read_list,
			},
		)
	}

	pub(crate) fn missing_program_list(&self, program: Option<&str>, text: &str) -> Vec<String> {
		let needed_list: Vec<String> = self.loaded(text).map_or_default(|project| {
			project
				.check_list
				.iter()
				.flat_map(needed_program_list)
				.collect()
		});
		let mut missing_list: Vec<String> = program
			.filter(|name| self.found_program(name).is_none())
			.map(ToOwned::to_owned)
			.into_iter()
			.collect();
		for name in needed_list {
			if !self.has_companion(&name) && !missing_list.contains(&name) {
				missing_list.push(name);
			}
		}
		missing_list
	}

	pub(crate) fn path_reference_list(&self) -> Vec<&Path> {
		self.path_list.iter().map(PathBuf::as_path).collect()
	}

	pub(crate) fn same_content(&self, outside: &Path) -> Option<&Path> {
		let wanted = fs::read(outside).ok()?;
		let name = outside.file_name()?.to_string_lossy().into_owned();
		self.path_list
			.iter()
			.filter(|path| {
				path.file_name()
					.is_some_and(|own| name.ends_with(&*own.to_string_lossy()))
			})
			.find(|path| self.content(path).as_ref() == Some(&wanted))
			.map(PathBuf::as_path)
	}

	pub(crate) fn script_head(&self, path: &Path) -> Option<Vec<u8>> {
		self.content(path)
			.map(|content| script_head(&content).to_vec())
	}

	pub(crate) fn text(&self, path: &Path) -> Option<String> {
		String::from_utf8(self.content(path)?).ok()
	}
}

fn found_in<'folder>(
	mut folder_list: impl Iterator<Item = &'folder PathBuf>,
	name: &str,
) -> Option<PathBuf> {
	folder_list.find_map(|folder| {
		let program = folder.join(name);
		is_program(&program).then_some(program)
	})
}

fn is_program(path: &Path) -> bool {
	path.metadata().is_ok_and(|metadata| {
		metadata.is_file() && metadata.permissions().mode() & EXECUTABLE_MASK != 0
	})
}
