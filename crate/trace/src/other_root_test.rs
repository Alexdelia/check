use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::{Access, Place, RecordedInput, Trace};

struct Pair {
	_folder: TempDir,
	top: PathBuf,
}

impl Pair {
	fn difference(&self, recorded: &RecordedInput, root: &str, fixed: &str) -> Option<String> {
		let fixed_folder = self.top.join(fixed);
		recorded
			.difference(&Place {
				fixed: &|path| !fixed.is_empty() && path.starts_with(&fixed_folder),
				ignored: &|_| false,
				root: &self.top.join(root),
				tracked: &|_| None,
			})
			.unwrap()
			.map(|path| {
				let shown = path.strip_prefix(&self.top).unwrap_or(&path);
				shown.display().to_string()
			})
	}

	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		for root in ["one/w", "two/w", "far/below/w"] {
			fs::create_dir_all(top.join(root)).unwrap();
		}
		Self {
			_folder: folder,
			top,
		}
	}

	fn record(&self, access_list: &[(&str, Access)]) -> RecordedInput {
		let trace = Trace {
			access_map: access_list
				.iter()
				.map(|(name, access)| (self.top.join(name), *access))
				.collect(),
			..Trace::default()
		};
		RecordedInput::new(
			&trace,
			&Place {
				fixed: &|_| false,
				ignored: &|_| false,
				root: &self.top.join("one/w"),
				tracked: &|_| None,
			},
		)
		.unwrap()
	}

	fn write(&self, name: &str, text: &str) {
		let path = self.top.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}

#[test]
fn another_root_compares_the_file_beside_itself() {
	let pair = Pair::new();
	pair.write("one/out", "good");
	let recorded = pair.record(&[("one/out", Access::Read)]);
	assert_eq!(pair.difference(&recorded, "one/w", ""), None);
	assert_eq!(
		pair.difference(&recorded, "two/w", "").as_deref(),
		Some("two/out")
	);
	pair.write("two/out", "bad");
	assert_eq!(
		pair.difference(&recorded, "two/w", "").as_deref(),
		Some("two/out")
	);
	pair.write("two/out", "good");
	assert_eq!(pair.difference(&recorded, "two/w", ""), None);
	assert_eq!(
		pair.difference(&recorded, "far/below/w", "").as_deref(),
		Some("far/below/out")
	);
}

#[test]
fn file_missing_above_1_root_and_present_above_another_differs() {
	let pair = Pair::new();
	let recorded = pair.record(&[("one/setting", Access::Absent), ("setting", Access::Absent)]);
	assert_eq!(pair.difference(&recorded, "two/w", ""), None);
	pair.write("far/setting", "");
	assert_eq!(
		pair.difference(&recorded, "far/below/w", "").as_deref(),
		Some("far/setting")
	);
}

#[test]
fn fixed_place_is_the_same_for_every_root() {
	let pair = Pair::new();
	pair.write("one/home/a", "1");
	let recorded = pair.record(&[("one/home/a", Access::Read)]);
	assert_eq!(pair.difference(&recorded, "two/w", "one/home"), None);
	pair.write("one/home/a", "2");
	assert_eq!(
		pair.difference(&recorded, "two/w", "one/home").as_deref(),
		Some("one/home/a")
	);
}

#[test]
fn place_far_from_every_root_is_the_same_for_every_root() {
	let pair = Pair::new();
	let recorded = pair.record(&[("/", Access::Stat), ("/no-such-file", Access::Absent)]);
	assert_eq!(pair.difference(&recorded, "far/below/w", ""), None);
	assert!(
		recorded
			.path_list()
			.any(|(path, _)| path == Path::new("/no-such-file"))
	);
}
