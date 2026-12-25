use std::env;
use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use tempfile::TempDir;

use crate::program_path::{ProgramFound, ProgramSearch};

fn write(folder: &Path, name: &str, mode: u32) {
	let path = folder.join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(&path, "").unwrap();
	fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
}

#[test]
fn file_without_the_executable_bit_is_named_only_when_no_other_one_starts() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	write(root, "one/tool", 0o644);
	write(root, "one/plain", 0o644);
	write(root, "two/tool", 0o755);
	let search_path = env::join_paths(["one", "two"]).unwrap();
	let found = |name: &str| {
		ProgramSearch {
			directory: root,
			name: OsStr::new(name),
			search_path: Some(&search_path),
		}
		.found()
	};

	assert_eq!(found("tool"), ProgramFound::Ready);
	assert_eq!(
		found("plain"),
		ProgramFound::NotExecutable(root.join("one/plain"))
	);
	assert_eq!(
		found("one/tool"),
		ProgramFound::NotExecutable(root.join("one/tool"))
	);
	assert_eq!(found("absent"), ProgramFound::Absent);
	assert_eq!(found("./one"), ProgramFound::Absent);
}
