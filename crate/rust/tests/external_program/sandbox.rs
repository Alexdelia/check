use std::ffi::OsString;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use capture::StepRunner;
use once::KeyEncoder;
use rust::{CoverageFloor, TestEnd, TestReport, TestRequest, run_test};
use tempfile::TempDir;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::folder_memory::FolderMemory;
use crate::program::{environment, run, target_runner};
use crate::shelf::beside_the_shelf;
use crate::system_step::{SystemStep, wait};

const FILE_LIST: [(&str, &str); 9] = [
	(
		"Cargo.toml",
		"[workspace]\nmembers = [\"part\", \"tool\"]\nresolver = \"3\"\n",
	),
	(
		"Cargo.lock",
		"version = 4\n\n[[package]]\nname = \"part\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"tool\"\nversion = \"0.1.0\"\ndependencies = [\n \"part\",\n]\n",
	),
	("nextest.toml", "[profile.default]\nretries = 0\n"),
	(
		"part/Cargo.toml",
		"[package]\nname = \"part\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
	),
	(
		"part/src/lib.rs",
		"pub fn double(number: u32) -> u32 {\n\tnumber * 2\n}\n\npub fn half(number: u32) -> u32 {\n\tnumber / 2\n}\n\n#[cfg(test)]\nmod part_test;\n",
	),
	("part/answer.snap", "42"),
	(
		"part/src/part_test.rs",
		"use std::fs;\n\nuse super::{double, half};\n\n#[test]\nfn answer() {\n\tlet path = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/answer.snap\");\n\tassert_eq!(double(21).to_string(), fs::read_to_string(path).unwrap().trim());\n}\n\n#[test]\nfn halved() {\n\tassert_eq!(half(8), 4);\n}\n",
	),
	(
		"tool/src/main.rs",
		"fn main() {\n\tprintln!(\"{}\", part::double(4));\n}\n",
	),
	(
		"tool/tests/run.rs",
		"use std::process::Command;\n\n#[test]\nfn tool_prints() {\n\tlet output = Command::new(env!(\"CARGO_BIN_EXE_tool\")).output().unwrap();\n\tassert_eq!(String::from_utf8_lossy(&output.stdout), \"8\\n\");\n}\n",
	),
];
const TOOL_MANIFEST: &str = "[package]\nname = \"tool\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\npart = { path = \"../part\" }\n";

#[derive(Debug)]
pub(crate) struct Sandbox {
	pub coverage: Option<CoverageFloor>,
	pub folder: TempDir,
	pub force: bool,
	pub ignored_list: Vec<&'static str>,
	pub memory: FolderMemory,
	pub place: &'static str,
	pub target: &'static str,
}

#[derive(Debug)]
pub(crate) struct Outcome {
	pub end: TestEnd,
	pub label_list: Vec<String>,
}

impl Outcome {
	pub(crate) fn report(&self) -> &TestReport {
		let TestEnd::Judged(report) = &self.end else {
			panic!("{end:#?}", end = self.end);
		};
		report
	}

	pub(crate) fn run_list(&self) -> Vec<&str> {
		self.report()
			.text
			.lines()
			.filter_map(|line| line.trim().strip_prefix("run  "))
			.map(|line| line.split_once(": ").unwrap().0)
			.collect()
	}
}

impl Sandbox {
	pub(crate) fn copy_project(&self, place: &str) {
		let mut entry_list = Vec::new();
		collect(&self.root(), Path::new(""), &mut entry_list);
		for (name, _) in entry_list {
			let copy = self.path(place).join(&name);
			fs::create_dir_all(copy.parent().unwrap()).unwrap();
			let _: u64 = fs::copy(self.root().join(&name), copy).unwrap();
		}
	}

	pub(crate) fn env_list(&self) -> Vec<(OsString, OsString)> {
		environment(&self.path("home"))
	}

	pub(crate) fn lock(&self) {
		drop(run(
			"cargo",
			&["generate-lockfile", "--offline"],
			&self.root(),
			&self.env_list(),
		));
	}

	pub(crate) fn new() -> Self {
		Self::placed("project")
	}

	pub(crate) fn passed(&self) -> Outcome {
		let outcome = self.run();
		assert!(
			outcome.report().passed,
			"{text}",
			text = outcome.report().text
		);
		assert_eq!(outcome.report().finding_list, []);
		outcome
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().canonicalize().unwrap().join(name)
	}

	pub(crate) fn placed(place: &'static str) -> Self {
		let folder = TempDir::new().unwrap();
		let root = folder.path().canonicalize().unwrap();
		let sandbox = Self {
			coverage: Some(CoverageFloor {
				function: 100.0,
				line: 100.0,
				region: 100.0,
			}),
			folder,
			force: false,
			ignored_list: Vec::new(),
			memory: FolderMemory::new(root.join("memory")),
			place,
			target: "target",
		};
		fs::create_dir_all(sandbox.path("home")).unwrap();
		for (name, content) in FILE_LIST {
			sandbox.write(name, content);
		}
		sandbox.write("tool/Cargo.toml", TOOL_MANIFEST);
		sandbox
	}

	pub(crate) fn replace(&self, name: &str, old: &str, new: &str) {
		let path = self.root().join(name);
		let content = fs::read_to_string(&path).unwrap();
		assert!(content.contains(old), "{name}");
		self.write(name, &content.replace(old, new));
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.path(self.place)
	}

	pub(crate) fn run(&self) -> Outcome {
		let step = SystemStep::default();
		let end = self.run_with(&step);
		Outcome {
			end,
			label_list: step.label_list(),
		}
	}

	pub(crate) fn run_with(&self, step: &dyn StepRunner) -> TestEnd {
		let scratch = TempDir::new_in(self.folder.path()).unwrap();
		let root = self.root();
		beside_the_shelf(self, || {
			wait(run_test(
				&TestRequest {
					argument_list: &["--workspace".to_owned()],
					config: Some(&root.join("nextest.toml")),
					coverage: self.coverage,
					document: &|path| path.extension().is_some_and(|extension| extension == "md"),
					env_list: &self.env_list(),
					environment: "",
					force: self.force,
					identity: KeyEncoder::new("external-program", 1).key(),
					input: &|_| true,
					outside_list: &[],
					profile: None,
					root: &root,
					runner: &[target_runner().to_string_lossy().into_owned()],
					scratch: scratch.path(),
					slot: &|| 2,
					target_dir: &self.path(self.target),
					tree: &self.tree(),
				},
				step,
				&self.memory,
				&|_| {},
			))
		})
	}

	pub(crate) fn touch_old(&self, name: &str) {
		File::options()
			.write(true)
			.open(self.root().join(name))
			.unwrap()
			.set_modified(SystemTime::UNIX_EPOCH)
			.unwrap();
	}

	pub(crate) fn tree(&self) -> Tree {
		let mut entry_list = Vec::new();
		collect(&self.root(), Path::new(""), &mut entry_list);
		entry_list.retain(|(name, _)| {
			self.ignored_list
				.iter()
				.all(|ignored| name != Path::new(ignored))
		});
		Tree::from_entry_list(entry_list)
	}

	pub(crate) fn without_coverage() -> Self {
		Self {
			coverage: None,
			..Self::new()
		}
	}

	pub(crate) fn write(&self, name: &str, content: &str) {
		let path = self.root().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
}

fn collect(root: &Path, inside: &Path, entry_list: &mut Vec<(PathBuf, Entry)>) {
	for entry in fs::read_dir(root.join(inside)).unwrap() {
		let name = inside.join(entry.unwrap().file_name());
		if root.join(&name).is_dir() {
			collect(root, &name, entry_list);
		} else {
			let content = fs::read(root.join(&name)).unwrap();
			entry_list.push((
				name,
				Entry {
					id: ObjectId::of_blob(ObjectFormat::Sha1, &content),
					kind: EntryKind::File,
				},
			));
		}
	}
}
