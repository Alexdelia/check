use std::cell::Cell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use capture::{Call, LocalFuture, StepEnd, StepRunner};
use tempfile::TempDir;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use super::{AnswerStep, ElfSection, MemoryMap, elf_file, key, listing, metadata, ran, wait};
use crate::{CoverageFloor, TestEnd, TestProgress, TestReport, TestRequest, run_test};

const FULL: CoverageFloor = CoverageFloor {
	function: 100.0,
	line: 100.0,
	region: 100.0,
};

pub(crate) struct Project {
	pub argument_list: Vec<String>,
	pub config: Option<PathBuf>,
	pub coverage: Option<CoverageFloor>,
	pub env_list: Vec<(OsString, OsString)>,
	pub environment: &'static str,
	pub folder: TempDir,
	pub force: bool,
	pub is_stopped: Cell<bool>,
	pub memory: MemoryMap,
	pub profile: Option<&'static str>,
	pub slot: Cell<u32>,
}

impl Project {
	pub(crate) fn covered(mut self) -> Self {
		self.coverage = Some(FULL);
		for name in ["llvm-cov", "llvm-profdata"] {
			self.write(&format!("toolchain/bin/{name}"), "");
		}
		self.write("tool/cargo-llvm-cov", "");
		self
	}

	pub(crate) fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let path = folder.path().canonicalize().unwrap().join("tool");
		let project = Self {
			argument_list: vec!["--workspace".to_owned()],
			config: None,
			coverage: None,
			environment: "",
			env_list: vec![
				("PATH".into(), path.into()),
				("HOME".into(), "/home/me".into()),
			],
			folder,
			force: false,
			is_stopped: Cell::new(false),
			memory: MemoryMap::new(),
			profile: None,
			slot: Cell::new(3),
		};
		for (name, content) in [
			("Cargo.toml", "[workspace]"),
			("crate/one/src/lib.rs", "pub fn one() {\n\tstop();\n}\n"),
			("crate/one/data.txt", "1"),
			("crate/two/tests/run.rs", "run"),
		] {
			project.write(name, content);
		}
		for name in ["one-1", "two-1", "run-1", "two"] {
			project.write_binary(name, "code", "map");
		}
		project
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.root().join(name)
	}

	pub(crate) fn report(&self, step: &AnswerStep<'_>) -> TestReport {
		let end = self.run(step);
		let shown = format!("{end:?}");
		let TestEnd::Judged(report) = end else {
			panic!("{shown}");
		};
		report
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.folder.path().canonicalize().unwrap()
	}

	pub(crate) fn run(&self, step: &AnswerStep<'_>) -> TestEnd {
		self.run_watched(step, &|_| {})
	}

	pub(crate) fn run_watched(
		&self,
		step: &dyn StepRunner,
		progress: &dyn Fn(TestProgress),
	) -> TestEnd {
		let _: Option<()> = fs::remove_dir_all(self.path("scratch")).ok();
		fs::create_dir_all(self.path("scratch")).unwrap();
		self.with_request(|request| {
			let future: LocalFuture<'_, TestEnd> = run_test(request, step, &self.memory, progress);
			wait(future)
		})
	}

	pub(crate) fn tool_step<'answer>(
		&self,
		answer: impl Fn(&str, &Call) -> Option<StepEnd> + 'answer,
	) -> AnswerStep<'answer> {
		let root = self.root();
		AnswerStep::new(move |label, call| {
			answer(label, call).unwrap_or_else(|| match label {
				"build" => ran(&listing(&root)),
				"metadata" => ran(&metadata(&root)),
				"merge coverage" => {
					let merged = call.argv().last().copied().unwrap().to_owned();
					fs::write(merged, "profile").unwrap();
					ran("")
				}
				_ => ran(""),
			})
		})
	}

	fn tree(&self) -> Tree {
		let mut entry_list = Vec::new();
		collect(&self.root(), Path::new(""), &mut entry_list);
		Tree::from_entry_list(entry_list)
	}

	pub(crate) fn with_request<T>(&self, action: impl FnOnce(&TestRequest<'_>) -> T) -> T {
		action(&TestRequest {
			argument_list: &self.argument_list,
			config: self.config.as_deref(),
			coverage: self.coverage,
			ended: &|_| {},
			document: &|path| path.extension().is_some_and(|extension| extension == "md"),
			env_list: &self.env_list,
			environment: self.environment,
			force: self.force,
			identity: key("identity"),
			input: &|_| true,
			is_stopped: &|| self.is_stopped.get(),
			outside_list: &[],
			profile: self.profile,
			root: &self.root(),
			runner: &["/bin/check tool".to_owned(), "target-runner".to_owned()],
			scratch: &self.path("scratch"),
			slot: &|| self.slot.get(),
			target_dir: &self.path("target"),
			tree: &self.tree(),
		})
	}

	pub(crate) fn write(&self, name: &str, content: &str) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}

	pub(crate) fn write_binary(&self, name: &str, code: &str, mapping: &str) {
		let path = self.path("target/debug").join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		let content = elf_file(&[
			ElfSection::allocated(".text", code.as_bytes()),
			ElfSection::loose("__llvm_covmap", mapping.as_bytes()),
		]);
		fs::write(path, content).unwrap();
	}
}

fn collect(root: &Path, inside: &Path, entry_list: &mut Vec<(PathBuf, Entry)>) {
	for entry in fs::read_dir(root.join(inside)).unwrap() {
		let name = inside.join(entry.unwrap().file_name());
		if [
			"scratch",
			"target",
			"target.input.json",
			"tool",
			"toolchain",
		]
		.iter()
		.any(|skipped| name == Path::new(skipped))
		{
			continue;
		}
		if root.join(&name).is_dir() {
			collect(root, &name, entry_list);
		} else {
			let content = fs::read(root.join(&name)).unwrap();
			let id = ObjectId::of_blob(ObjectFormat::Sha1, &content);
			let kind = EntryKind::File;
			entry_list.push((name, Entry { id, kind }));
		}
	}
}
