use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;

use capture::LocalFuture;
use judge::{CommandRequest, StoredTestMemory, TestRuleRequest, judge_command, judge_test};
use rewrite::{FormatRequest, judge_format};
use setting::{CacheRule, Kind, TestRule, ToolCommand, ToolFormat};
use trace::RecordedInput;
use verdict::{Breakage, JudgeEnd, Judgment, Subject};

use crate::cargo_target::CargoTarget;
use crate::check_job::CheckJob;
use crate::companion::companion_list;
use crate::execution::Execution;
use crate::package_memory::PackageMemory;
use crate::place_reader::place_reader;

const PROFILE_FOLDER: &str = "profile";

#[derive(Debug)]
pub(crate) struct Judged {
	pub built_input: Option<RecordedInput>,
	pub judgment: Judgment,
	pub unkeyed_input_list: Vec<PathBuf>,
}

impl From<Judgment> for Judged {
	fn from(judgment: Judgment) -> Self {
		Self {
			built_input: None,
			unkeyed_input_list: Vec::new(),
			judgment,
		}
	}
}

impl Judged {
	pub(crate) fn broken(message: String) -> Self {
		Self::from(Judgment::without_unit(
			JudgeEnd::Broken(Breakage {
				help: None,
				message,
				missing_program: None,
			}),
			String::new(),
		))
	}

	pub(crate) fn without(self, subject_set: &BTreeSet<Subject>) -> Self {
		Self {
			judgment: self.judgment.without(subject_set),
			..self
		}
	}
}

fn command_judged<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	command: &'call ToolCommand,
) -> LocalFuture<'call, Judged> {
	Box::pin(async move {
		let subject_list = subject_list(job);
		let judgment = judge_command(&CommandRequest {
			check: &job.planned.check,
			command,
			env_list: &execution.prepared.env_list,
			permit: &job.run.permit,
			permit_count: job.run.permit_count,
			progress: &|progress| execution.progress.tell(progress),
			project_file: &job.project_file(),
			root: &execution.admission.place.root,
			scratch: &execution.prepared.folder.scratch,
			settled: &|end| execution.flow.add(end),
			step: execution.step,
			subject_list: &subject_list,
		})
		.await;
		judgment.into()
	})
}

fn format_judged<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	format: &'call ToolFormat,
) -> LocalFuture<'call, Judged> {
	Box::pin(async move {
		let subject_list = subject_list(job);
		let root = &execution.admission.place.root;
		let rewrite = judge_format(&FormatRequest {
			check: &job.planned.check,
			companion_list: &companion_list(format, job.ready, root, &subject_list),
			env_list: &execution.prepared.env_list,
			format,
			permit: &job.run.permit,
			permit_count: job.run.permit_count,
			progress: &|progress| execution.progress.tell(progress),
			reader: &place_reader(root),
			root,
			scratch: &execution.prepared.folder.scratch,
			settled: &|end| execution.flow.add(end),
			step: execution.step,
			subject_list: &subject_list,
		})
		.await;
		rewrite.judgment.into()
	})
}

pub(crate) fn judged<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Judged> {
	Box::pin(async move {
		let Some(target) = CargoTarget::of(job, execution) else {
			return kind_judged(job, execution).await;
		};
		let unit = match target.prepare().await {
			Err(error) => {
				return Judged::broken(format!("cannot prepare the target folder: {error}"));
			}
			Ok(unit) => unit,
		};
		let judged = kind_judged(job, execution).await;
		match target.recorded(unit).await {
			Err(error) => Judged::broken(format!(
				"cannot keep the state of the target folder: {error}"
			)),
			Ok(built_input) => Judged {
				built_input,
				..judged
			},
		}
	})
}

fn kind_judged<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Judged> {
	match &job.planned.check.kind {
		Kind::Command(command) => command_judged(job, execution, command),
		Kind::Format(format) => format_judged(job, execution, format),
		Kind::Policy(_) => {
			Box::pin(async { Judged::broken("a policy has no process of its own".to_owned()) })
		}
		Kind::Test(rule) => test_judged(job, execution, rule),
	}
}

pub(crate) fn subject_list(job: &CheckJob<'_>) -> Vec<Subject> {
	job.ready
		.run_list
		.iter()
		.map(|unit| unit.subject.clone())
		.collect()
}

fn test_judged<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	rule: &'call TestRule,
) -> LocalFuture<'call, Judged> {
	Box::pin(async move {
		let Some(target_dir) = &execution.prepared.target_dir else {
			return Judged::broken("a test needs a target folder".to_owned());
		};
		let memory = match test_memory(job, execution) {
			Ok(memory) => memory,
			Err(error) => return Judged::broken(format!("cannot read the cache: {error}")),
		};
		let judged = judge_test(&TestRuleRequest {
			check: &job.planned.check,
			env_list: &execution.prepared.env_list,
			environment: &job.ready.environment.build_text(),
			force: job.run.opened.is_forced || job.planned.check.cache == CacheRule::Never,
			identity: job.ready.identity,
			memory: &memory,
			progress: &|progress| execution.progress.tell(progress),
			root: &execution.admission.place.root,
			rule,
			runner: &job.run.runner,
			scratch: &execution.prepared.folder.scratch,
			slot: &|| execution.admission.widened(job.run),
			step: execution.step,
			target_dir,
			tree: &job.listing().get().tree,
		})
		.await;
		drop(memory);
		Judged {
			built_input: None,
			unkeyed_input_list: judged.unkeyed_input_list,
			judgment: judged.judgment,
		}
	})
}

fn test_memory<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> io::Result<PackageMemory<'call>> {
	let opened = job.run.opened;
	let memory = StoredTestMemory {
		memory: RefCell::new(
			opened
				.store
				.memory(&job.ready.identity, job.ready.age_limit)?,
		),
		now: job.run.session.clock().now(),
		profile: opened.workspace.repository.root().join(PROFILE_FOLDER),
		store: opened.store.store().clone(),
	};
	Ok(PackageMemory {
		execution,
		job,
		memory,
	})
}
