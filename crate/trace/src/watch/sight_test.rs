use std::ffi::OsString;
use std::fs::{self, File};
use std::os::fd::AsRawFd as _;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process;

use rustix::fs::FileType;
use tempfile::TempDir;

use crate::watch::sight::{Sight, inside, sight};

struct Bench {
	_folder: TempDir,
	root: PathBuf,
}

impl Bench {
	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let root = folder.path().canonicalize().unwrap();
		fs::create_dir_all(root.join("real")).unwrap();
		fs::write(root.join("real/file"), "").unwrap();
		symlink("real", root.join("link")).unwrap();
		symlink("gone", root.join("dangling")).unwrap();
		symlink("round", root.join("round")).unwrap();
		Self {
			_folder: folder,
			root,
		}
	}

	fn real(&self, name: &str, follows: bool) -> Option<PathBuf> {
		real(&self.sight(name, follows))
	}

	fn sight(&self, name: &str, follows: bool) -> Sight {
		seen(&self.root.join(name), follows)
	}
}

fn real(found: &Sight) -> Option<PathBuf> {
	let name = found.thing()?.real.clone()?;
	Some(PathBuf::from(OsString::from_vec(name)))
}

fn seen(path: &Path, follows: bool) -> Sight {
	sight(path.as_os_str().as_bytes(), follows, process::id()).unwrap()
}

#[test]
fn state_and_real_name_of_a_path_are_told() {
	let bench = Bench::new();
	let file = bench.root.join("real/file");
	for name in ["real/file", "link/file", "link/../real/./file"] {
		assert_eq!(bench.real(name, true), Some(file.clone()), "{name}");
	}
	assert_eq!(bench.real("link", true), Some(bench.root.join("real")));
	let link = bench.sight("link", false);
	assert_eq!(link.thing().unwrap().kind, FileType::Symlink);
	assert_eq!(bench.sight("dangling", true), Sight::Missing);
	assert_eq!(bench.sight("gone/below", true), Sight::Missing);
	assert_eq!(bench.sight("real/file/below", true), Sight::NotFolder);
	assert_eq!(bench.sight("round", true), Sight::Refused);
	assert_eq!(bench.sight(&"n".repeat(300), true), Sight::TooLong);
}

#[test]
fn file_behind_a_descriptor_is_named_however_it_is_reached() {
	let bench = Bench::new();
	let path = bench.root.join("real/file");
	let file = File::open(&path).unwrap();
	let door = format!(
		"/proc/{process}/fd/{number}",
		process = process::id(),
		number = file.as_raw_fd()
	);
	symlink(&door, bench.root.join("hidden")).unwrap();
	assert_eq!(real(&seen(Path::new(&door), true)), Some(path.clone()));
	assert_eq!(bench.real("hidden", true), Some(path.clone()));
	fs::remove_file(&path).unwrap();
	let removed = seen(Path::new(&door), true);
	assert!(removed.thing().is_some());
	assert_eq!(real(&removed), None);
}

#[test]
fn folder_taken_as_root_is_never_left() {
	let bench = Bench::new();
	symlink("/file", bench.root.join("real/absolute")).unwrap();
	let folder = bench.root.join("real");
	for name in ["/file", "../file", "/../../absolute"] {
		let found = inside(folder.as_os_str().as_bytes(), name.as_bytes(), true).unwrap();
		assert_eq!(real(&found), Some(folder.join("file")), "{name}");
	}
}
