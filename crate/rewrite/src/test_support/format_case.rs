use std::cell::RefCell;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use capture::StepRunner;
use futures::executor::block_on;
use setting::{Check, FILE_NAME, ToolFormat, load};
use tokio::sync::Semaphore;
use verdict::{JudgeEnd, JudgeProgress, Subject};

use crate::test_support::project::Project;
use crate::{Companion, FormatRequest, Reader, Rewrite, judge_format};

const PERMIT_COUNT: usize = 4;

#[derive(Debug)]
pub(crate) struct FormatCase {
	pub check: Check,
	pub companion_list: Vec<PathBuf>,
	pub env_list: Vec<(OsString, OsString)>,
	pub format: ToolFormat,
	pub permit: Semaphore,
	pub progress_list: RefCell<Vec<JudgeProgress>>,
}

impl FormatCase {
	pub(crate) fn copy(argv: &[&str]) -> Self {
		Self::new(ToolFormat {
			argv: owned(argv),
			..ToolFormat::default()
		})
	}

	pub(crate) fn judge(
		&self,
		project: &Project,
		step: &dyn StepRunner,
		path_list: &[&str],
	) -> Rewrite {
		self.judge_with(project, step, &project.reader(), &file_list(path_list))
	}

	pub(crate) fn judge_with(
		&self,
		project: &Project,
		step: &dyn StepRunner,
		reader: &Reader,
		subject_list: &[Subject],
	) -> Rewrite {
		self.requested(project, step, reader, subject_list, |request| {
			block_on(judge_format(request))
		})
	}

	pub(crate) fn named(self, name: &str) -> Self {
		Self {
			check: Check {
				name: name.to_owned(),
				..self.check
			},
			..self
		}
	}

	pub(crate) fn new(format: ToolFormat) -> Self {
		Self {
			check: sample_check(),
			companion_list: Vec::new(),
			env_list: Vec::new(),
			format,
			permit: Semaphore::new(PERMIT_COUNT),
			progress_list: RefCell::default(),
		}
	}

	pub(crate) fn requested<T>(
		&self,
		project: &Project,
		step: &dyn StepRunner,
		reader: &Reader,
		subject_list: &[Subject],
		act: impl FnOnce(&FormatRequest<'_>) -> T,
	) -> T {
		let progress = |progress| self.progress_list.borrow_mut().push(progress);
		let companion_list: Vec<Companion> = self
			.companion_list
			.iter()
			.map(|path| Companion::found(project.root(), path.clone()))
			.collect();
		act(&FormatRequest {
			check: &self.check,
			companion_list: &companion_list,
			env_list: &self.env_list,
			format: &self.format,
			permit: &self.permit,
			permit_count: PERMIT_COUNT,
			progress: &progress,
			reader,
			root: project.root(),
			scratch: project.scratch(),
			settled: &|_| {},
			step,
			subject_list,
		})
	}

	pub(crate) fn stdin(argv: &[&str]) -> Self {
		Self::new(ToolFormat {
			argv: owned(argv),
			stdin: true,
			..ToolFormat::default()
		})
	}
}

pub(crate) fn broken_message(rewrite: &Rewrite) -> &str {
	match &rewrite.judgment.end {
		JudgeEnd::Broken(breakage) => &breakage.message,
		end @ (JudgeEnd::Judged | JudgeEnd::Stopped | JudgeEnd::TimedOut) => {
			panic!("not broken: {end:?}")
		}
	}
}

pub(crate) fn failed_list(rewrite: &Rewrite) -> Vec<String> {
	rewrite
		.judgment
		.failed_list
		.iter()
		.flat_map(|unit| {
			unit.failure.finding_list.iter().map(|finding| {
				format!(
					"{place}: {message}",
					message = finding.message,
					place = finding.place()
				)
			})
		})
		.collect()
}

pub(crate) fn file_list(path_list: &[&str]) -> Vec<Subject> {
	path_list
		.iter()
		.map(|path| Subject::File(PathBuf::from(path)))
		.collect()
}

pub(crate) fn owned(argv: &[&str]) -> Vec<String> {
	argv.iter().map(|argument| (*argument).to_owned()).collect()
}

fn sample_check() -> Check {
	let text = "[check.sample]\nformat = [\"sample\"]\ninput = []\n";
	load(Path::new(FILE_NAME), &|_| Ok(Some(text.to_owned())))
		.unwrap()
		.check_list
		.remove(0)
}
