use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

const EXECUTE_BIT_SET: u32 = 0o111;

pub(crate) struct FoundProgram {
	pub is_linked: bool,
	pub path: PathBuf,
}

#[derive(Clone, Copy)]
pub(crate) struct ProgramSearch<'search> {
	pub caller: &'search [PathBuf],
	pub found: &'search [PathBuf],
	pub shell: Option<&'search [PathBuf]>,
}

impl ProgramSearch<'_> {
	pub(crate) fn find(&self, name: &str) -> Option<FoundProgram> {
		if Path::new(name).is_absolute() {
			return Some(PathBuf::from(name))
				.filter(|path| is_program(path))
				.map(|path| FoundProgram {
					is_linked: false,
					path,
				});
		}
		found_in(self.found, name)
			.or_else(|| found_in(self.shell?, name))
			.map(|path| FoundProgram {
				is_linked: false,
				path,
			})
			.or_else(|| {
				found_in(self.caller, name).map(|path| FoundProgram {
					is_linked: self.shell.is_some(),
					path,
				})
			})
	}

	pub(crate) fn find_list(&self, name: &str) -> Vec<PathBuf> {
		self.found
			.iter()
			.chain(self.shell.into_iter().flatten())
			.chain(self.caller)
			.map(|folder| folder.join(name))
			.filter(|path| is_program(path))
			.collect()
	}
}

fn found_in(folder_list: &[PathBuf], name: &str) -> Option<PathBuf> {
	folder_list
		.iter()
		.map(|folder| folder.join(name))
		.find(|path| is_program(path))
}

fn is_program(path: &Path) -> bool {
	fs::metadata(path).is_ok_and(|metadata| {
		metadata.is_file() && metadata.permissions().mode() & EXECUTE_BIT_SET != 0
	})
}
