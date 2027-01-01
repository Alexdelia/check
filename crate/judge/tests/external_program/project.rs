use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, StepRunner};
use finding::ProjectFile;
use futures::executor::block_on;
use judge::{CommandRequest, judge_command, repair_command};
use setting::{Check, Kind, ToolCommand, load};
use tempfile::TempDir;
use tokio::sync::Semaphore;
use verdict::{Judgment, Subject};

use crate::program::environment;
use crate::steady_step::SteadyStep;

type Work = for<'run> fn(&'run CommandRequest<'run>) -> LocalFuture<'run, Judgment>;

#[derive(Debug)]
pub(crate) struct Project {
	pub check: Check,
	pub folder: TempDir,
	pub permit_count: usize,
}

impl Project {
	pub(crate) fn command(&self) -> ToolCommand {
		let Kind::Command(command) = &self.check.kind else {
			panic!("{kind:?}", kind = self.check.kind);
		};
		command.clone()
	}

	pub(crate) fn env_list(&self) -> Vec<(OsString, OsString)> {
		environment(&self.path("home"))
	}

	pub(crate) fn judge(&self, name_list: &[&[u8]]) -> Judgment {
		self.judge_with(name_list, &SteadyStep::default())
	}

	pub(crate) fn judge_whole(&self) -> Judgment {
		self.run(&[Subject::Project], &SteadyStep::default(), judge_command)
	}

	pub(crate) fn judge_with(&self, name_list: &[&[u8]], step: &dyn StepRunner) -> Judgment {
		self.run(&file_list(name_list), step, judge_command)
	}

	pub(crate) fn new(setting: &str) -> Self {
		let folder = TempDir::new().unwrap();
		let project = Self {
			check: check_of(setting, folder.path()),
			folder,
			permit_count: 4,
		};
		for name in ["home", "project"] {
			fs::create_dir_all(project.path(name)).unwrap();
		}
		project
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().canonicalize().unwrap().join(name)
	}

	pub(crate) fn repair(&self, name_list: &[&[u8]]) -> Judgment {
		self.run(
			&file_list(name_list),
			&SteadyStep::default(),
			repair_command,
		)
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.path("project")
	}

	fn run(&self, subject_list: &[Subject], step: &dyn StepRunner, work: Work) -> Judgment {
		block_on(work(&CommandRequest {
			check: &self.check,
			command: &self.command(),
			env_list: &self.env_list(),
			permit: &Semaphore::new(self.permit_count),
			permit_count: self.permit_count,
			progress: &|_| {},
			project_file: &ProjectFile::new(Vec::new),
			root: &self.root(),
			scratch: &self.path("scratch"),
			settled: &|_| {},
			step,
			subject_list,
		}))
	}

	pub(crate) fn text(&self, name: &str) -> String {
		fs::read_to_string(self.root().join(name)).unwrap()
	}

	pub(crate) fn write<N>(&self, name: N, content: &str)
	where
		N: AsRef<[u8]>,
	{
		let path = self.root().join(OsStr::from_bytes(name.as_ref()));
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
}

pub(crate) fn check_of(setting: &str, root: &Path) -> Check {
	let project = load(Path::new("check.toml"), &|path| {
		Ok(if path == Path::new("check.toml") {
			Some(setting.to_owned())
		} else {
			fs::read_to_string(root.join(path)).ok()
		})
	})
	.unwrap_or_else(|error| panic!("{error:?}"));
	project.check_list.into_iter().next().unwrap()
}

pub(crate) fn file(name: &[u8]) -> Subject {
	Subject::File(PathBuf::from(OsStr::from_bytes(name)))
}

fn file_list(name_list: &[&[u8]]) -> Vec<Subject> {
	name_list.iter().copied().map(file).collect()
}

pub(crate) fn failed_list(judgment: &Judgment) -> Vec<Subject> {
	judgment
		.failed_list
		.iter()
		.map(|unit| unit.subject.clone())
		.collect()
}
