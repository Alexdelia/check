use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, StepRunner};
use finding::{Parser, ProjectFile};
use futures::executor::block_on;
use setting::{Check, ToolCommand};
use tempfile::TempDir;
use tokio::sync::Semaphore;
use verdict::{JudgeProgress, Judgment, Subject};

use crate::test_support::{check_of, command_of};
use crate::{CommandRequest, judge_command, repair_command};

type Work = for<'run> fn(&'run CommandRequest<'run>) -> LocalFuture<'run, Judgment>;

#[derive(Debug)]
pub(crate) struct Bench {
	pub check: Check,
	pub command: ToolCommand,
	pub env_list: Vec<(OsString, OsString)>,
	pub folder: TempDir,
	pub permit_count: usize,
	pub progress_list: RefCell<Vec<JudgeProgress>>,
	pub project_list: Vec<PathBuf>,
	pub subject_list: Vec<Subject>,
}

impl Bench {
	pub(crate) fn directory(mut self, directory: &str) -> Self {
		self.check.directory = PathBuf::from(directory);
		self
	}

	pub(crate) fn judge(&self, step: &dyn StepRunner) -> Judgment {
		self.run(step, judge_command)
	}

	pub(crate) fn new(argv: &[&str], subject_list: Vec<Subject>) -> Self {
		let check = check_of(
			"[check.tool]\ncommand = [\"tool\"]\nfile = [\"**\"]\ninput = []\nbatch = true\n",
		);
		let command = ToolCommand {
			argv: argv.iter().map(|&word| word.to_owned()).collect(),
			parser: Parser::Gcc,
			..command_of(&check)
		};
		Self {
			check,
			command,
			env_list: Vec::new(),
			folder: TempDir::new().unwrap(),
			permit_count: 1,
			progress_list: RefCell::default(),
			project_list: Vec::new(),
			subject_list,
		}
	}

	pub(crate) fn of_file(argv: &[&str], name_list: &[&str]) -> Self {
		let subject_list = name_list
			.iter()
			.map(|name| Subject::File(PathBuf::from(name)))
			.collect();
		Self::new(argv, subject_list)
	}

	pub(crate) fn repair(&self, step: &dyn StepRunner) -> Judgment {
		self.run(step, repair_command)
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.folder.path().join("project")
	}

	fn run(&self, step: &dyn StepRunner, work: Work) -> Judgment {
		self.run_with(step, &Semaphore::new(self.permit_count), work)
	}

	pub(crate) fn run_with(
		&self,
		step: &dyn StepRunner,
		permit: &Semaphore,
		work: Work,
	) -> Judgment {
		fs::create_dir_all(self.root()).unwrap();
		block_on(work(&CommandRequest {
			check: &self.check,
			command: &self.command,
			env_list: &self.env_list,
			permit,
			permit_count: self.permit_count,
			progress: &|progress| self.progress_list.borrow_mut().push(progress),
			project_file: &{
				let list = self.project_list.clone();
				ProjectFile::new(move || list.clone())
			},
			root: &self.root(),
			scratch: &self.scratch(),
			settled: &|_| {},
			step,
			subject_list: &self.subject_list,
		}))
	}

	pub(crate) fn scratch(&self) -> PathBuf {
		self.folder.path().join("scratch")
	}

	pub(crate) fn write<P>(&self, name: P, content: &str)
	where
		P: AsRef<Path>,
	{
		let path = self.root().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, content).unwrap();
	}
}
