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
	pub caller_folder_list: &'search [PathBuf],
	pub shell_folder_list: Option<&'search [PathBuf]>,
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
		self.shell_folder_list
			.and_then(|folder_list| found_in(folder_list, name))
			.map(|path| FoundProgram {
				is_linked: false,
				path,
			})
			.or_else(|| {
				found_in(self.caller_folder_list, name).map(|path| FoundProgram {
					is_linked: self.shell_folder_list.is_some(),
					path,
				})
			})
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
