use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use trace::{Access, Place, Role};
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::unit::whole_file_list;
use crate::{Member, Membership, UnitShelf};

pub(crate) const NEW: FakeLayout = FakeLayout { is_new: true };
pub(crate) const OLD: FakeLayout = FakeLayout { is_new: false };
const TOOLCHAIN_STAMP: &str = "invoked.timestamp";

#[derive(Clone, Copy, Debug)]
pub(crate) struct FakeLayout {
	is_new: bool,
}

pub(crate) struct UnitProject {
	folder: TempDir,
	layout: FakeLayout,
	listed: Vec<(PathBuf, Entry)>,
	membership: Membership,
}

impl FakeLayout {
	fn fingerprint(self, name: &str, hash: &str) -> String {
		if self.is_new {
			format!("build/{name}/{hash}/fingerprint")
		} else {
			format!(".fingerprint/{name}-{hash}")
		}
	}

	pub(crate) fn script(self, name: &str) -> String {
		if self.is_new {
			format!("{name}/4444444444444444/out/build_script_build")
		} else {
			format!("{name}-4444444444444444/build-script-build")
		}
	}
}

impl UnitProject {
	fn built(&self, name: &str, text: &str) {
		let path = self.target().join("debug").join(name);
		drop(fs::remove_file(&path));
		write_at(&path, text);
	}

	pub(crate) fn compiled(&self, name: &str, hash: &str, source_list: &[&str]) {
		let output = if self.layout.is_new {
			format!("build/{name}/{hash}/out")
		} else {
			"deps".to_owned()
		};
		let told: String = source_list
			.iter()
			.flat_map(|source| [*source, ":\n"])
			.collect();
		self.built(&format!("{output}/{name}-{hash}.d"), &told);
		self.built(&format!("{output}/lib{name}-{hash}.rlib"), "built");
		self.fingerprinted(name, hash, &format!("lib-{name}"));
	}

	fn fingerprinted(&self, name: &str, hash: &str, target: &str) {
		let folder = self.layout.fingerprint(name, hash);
		self.built(&format!("{folder}/{TOOLCHAIN_STAMP}"), "");
		self.built(&format!("{folder}/dep-{target}"), "told");
		self.built(&format!("{folder}/{target}"), hash);
	}

	pub(crate) fn force(&self) {
		self.with_shelf(|shelf| shelf.settle(SystemTime::UNIX_EPOCH, true).unwrap());
	}

	pub(crate) fn has_instruction(&self, name: &str, hash: &str) -> bool {
		self.target()
			.join("debug")
			.join(self.instruction(name, hash))
			.exists()
	}

	pub(crate) fn holds(&self, hash: &str) -> bool {
		self.unit_file_list(hash)
			.iter()
			.any(|path| path.ends_with(TOOLCHAIN_STAMP))
	}

	fn instruction(&self, name: &str, hash: &str) -> String {
		if self.layout.is_new {
			format!("build/{name}/{hash}/run/stdout")
		} else {
			format!("build/{name}-{hash}/output")
		}
	}

	pub(crate) fn is_known_whole(&self) -> bool {
		self.with_shelf(|shelf| shelf.input(&[]).is_some())
	}

	pub(crate) fn list(&mut self, name: &str, text: &str) {
		self.write(name, text);
		self.listed.push((
			name.into(),
			Entry {
				id: ObjectId::of_blob(ObjectFormat::Sha1, text.as_bytes()),
				kind: EntryKind::File,
			},
		));
	}

	pub(crate) fn move_to(&self, hash: &str, time: SystemTime) {
		for path in self.unit_file_list(hash) {
			File::open(path).unwrap().set_modified(time).unwrap();
		}
	}

	pub(crate) fn needs(&self, name: &str, hash: &str, needed: &str) {
		let number = u64::from_str_radix(needed, 16).unwrap().swap_bytes();
		let folder = self.layout.fingerprint(name, hash);
		self.built(
			&format!("{folder}/lib-{name}.json"),
			&format!("{{\"deps\":[[1,\"any\",false,{number}]]}}"),
		);
	}

	pub(crate) fn new(layout: FakeLayout) -> Self {
		let folder = TempDir::new().unwrap();
		let member = |name: &str, runs_code| Member {
			directory: folder.path().join(name),
			name: name.to_owned(),
			runs_code,
		};
		let membership = Membership {
			member_list: vec![
				member("one", false),
				member("other", false),
				member("two", true),
			],
			root: folder.path().to_path_buf(),
		};
		let project = Self {
			folder,
			layout,
			listed: Vec::new(),
			membership,
		};
		project.write("one/src/lib.rs", "");
		project
	}

	pub(crate) fn record(&self) {
		self.record_since(later(2_000_000));
	}

	pub(crate) fn record_since(&self, started: SystemTime) {
		self.with_shelf(|shelf| shelf.record(&[], started).unwrap());
	}

	pub(crate) fn script_run(&self, name: &str, hash: &str, told: &str) {
		let instruction = self.instruction(name, hash);
		let generated = Path::new(&instruction)
			.parent()
			.unwrap()
			.join("made.rs")
			.display()
			.to_string();
		self.built(&instruction, told);
		self.built(&generated, "made");
		self.fingerprinted(name, hash, "run-build-script-build-script-build");
	}

	pub(crate) fn settle(&self, moment: SystemTime) {
		self.with_shelf(|shelf| shelf.settle(moment, false).unwrap());
	}

	pub(crate) fn settle_now(&self) {
		self.settle(later(2_200_000));
	}

	pub(crate) fn target(&self) -> PathBuf {
		self.folder.path().join("target")
	}

	pub(crate) fn unfinished(&self, name: &str, hash: &str) {
		let folder = self.layout.fingerprint(name, hash);
		self.built(&format!("{folder}/lib-{name}"), "");
	}

	pub(crate) fn unit_file_list(&self, hash: &str) -> Vec<PathBuf> {
		whole_file_list(&self.target())
			.into_iter()
			.filter(|path| path.to_string_lossy().contains(hash))
			.filter(|path| !path.ends_with("check-unit.json"))
			.collect()
	}

	fn with_shelf<Output>(&self, act: impl FnOnce(&UnitShelf<'_>) -> Output) -> Output {
		let root = self.folder.path();
		let role = |path: &Path, _: Access| {
			if path.starts_with(self.target()) {
				Role::Never
			} else {
				Role::Tree {
					id: None,
					path: path.strip_prefix(root).unwrap_or(path).to_path_buf(),
				}
			}
		};
		let content = |path: &Path, _: &fs::Metadata| fs::read_to_string(path);
		act(&UnitShelf {
			membership: &self.membership,
			place: &Place::new(root, &role, &content),
			target_dir: &self.target(),
			tree: &Tree::from_entry_list(self.listed.clone()),
		})
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		write_at(&self.folder.path().join(name), text);
	}

	pub(crate) fn write_as_of(&self, name: &str, text: &str, time: SystemTime) {
		self.write(name, text);
		File::options()
			.write(true)
			.open(self.folder.path().join(name))
			.unwrap()
			.set_modified(time)
			.unwrap();
	}
}

pub(crate) fn later(hour: u64) -> SystemTime {
	SystemTime::UNIX_EPOCH
		.checked_add(Duration::from_hours(hour))
		.unwrap()
}

fn write_at(path: &Path, text: &str) {
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, text).unwrap();
}
