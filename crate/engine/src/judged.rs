use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::PathBuf;

use capture::LocalFuture;
use judge::{
	CommandRequest, StoredTestMemory, SuiteOrder, TestRuleRequest, judge_command, judge_test,
};
use rewrite::{FormatRequest, judge_format};
use rust::StaleGuard;
use setting::{CacheRule, Kind, TestRule, ToolCommand, ToolFormat};
use tree::ObjectId;
use verdict::{Breakage, JudgeEnd, Judgment, Subject};

use crate::cargo_folder::{DOC, cargo_folder};
use crate::cargo_target::CargoTarget;
use crate::check_job::CheckJob;
use crate::companion::companion_list;
use crate::execution::Execution;
use crate::package_memory::PackageMemory;
use crate::place_reader::place_reader;
use crate::unit_flow::ended;
use crate::unkeyed_input::unkeyed_input_list;

const PROFILE_FOLDER: &str = "profile";

#[derive(Debug)]
pub(crate) struct Judged {
	pub judgment: Judgment,
	pub unkeyed_input_list: Vec<PathBuf>,
}

impl From<Judgment> for Judged {
	fn from(judgment: Judgment) -> Self {
		Self {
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

pub(crate) fn cargo_prepared<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, io::Result<()>> {
	Box::pin(async move {
		let (Some(folder), Some(target_dir)) = (
			cargo_folder(&job.planned.check),
			&execution.prepared.target_dir,
		) else {
			return Ok(());
		};
		let target = CargoTarget {
			env_list: &execution.prepared.env_list,
			environment: &job.ready.environment.build_text(),
			folder,
			input_map: &input_map(job),
			is_forced: job.run.opened.is_forced,
			is_guarded: is_guarded(job),
			repository: &job.run.opened.workspace.repository,
			root: &execution.admission.place.root,
			scratch: &execution.prepared.folder.scratch,
			step: execution.step,
			target_dir,
		};
		target.prepare().await.map_err(|error| {
			let place = target_dir.display();
			io::Error::new(error.kind(), format!("cannot prepare {place}: {error}"))
		})
	})
}

pub(crate) fn cargo_settled(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	unkeyed_input_list: &[PathBuf],
) -> io::Result<()> {
	let Some(target_dir) = execution
		.prepared
		.target_dir
		.as_ref()
		.filter(|_| is_guarded(job))
	else {
		return Ok(());
	};
	let guard = StaleGuard::new(target_dir);
	let is_unseen = cargo_folder(&job.planned.check) == Some(DOC) && !unkeyed_input_list.is_empty();
	if is_unseen {
		guard.forget()
	} else {
		guard.settle(&execution.admission.place.root)
	}
	.map_err(|error| {
		let folder = target_dir.display();
		io::Error::new(
			error.kind(),
			format!("cannot keep the state of {folder}: {error}"),
		)
	})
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
			progress: &|progress| execution.tell(progress),
			project_file: &job.project_file(),
			root: &execution.admission.place.root,
			scratch: &execution.prepared.folder.scratch,
			settled: &|end| ended(job, execution, end),
			step: execution.step,
			subject_list: &subject_list,
		})
		.await;
		if !matches!(judgment.end, JudgeEnd::Judged) {
			return judgment.into();
		}
		match unkeyed_input_list(job, execution, judgment.failed_list.is_empty()).await {
			Ok(unkeyed_input_list) => Judged {
				judgment,
				unkeyed_input_list,
			},
			Err(error) => Judged::broken(format!("cannot read what the build read: {error}")),
		}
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
			progress: &|progress| execution.tell(progress),
			reader: &place_reader(root),
			root,
			scratch: &execution.prepared.folder.scratch,
			settled: &|end| ended(job, execution, end),
			step: execution.step,
			subject_list: &subject_list,
		})
		.await;
		rewrite.judgment.into()
	})
}

fn is_guarded(job: &CheckJob<'_>) -> bool {
	!matches!(job.planned.check.kind, Kind::Test(_))
}

fn input_map(job: &CheckJob<'_>) -> BTreeMap<PathBuf, ObjectId> {
	let listing = job.listing();
	let tree = &listing.get().tree;
	let input_iter = job.ready.input_set.iter();
	input_iter
		.filter_map(|path| Some((path.clone(), tree.get(path)?.id)))
		.collect()
}

pub(crate) fn judged<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Judged> {
	Box::pin(async move {
		if let Err(error) = cargo_prepared(job, execution).await {
			return Judged::broken(error.to_string());
		}
		let judged = kind_judged(job, execution).await;
		cargo_settled(job, execution, &judged.unkeyed_input_list)
			.map_or_else(|error| Judged::broken(error.to_string()), |()| judged)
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
			is_stopped: &|| job.is_stopped(),
			memory: &memory,
			order: SuiteOrder::default(),
			progress: &|progress| execution.tell(progress),
			root: &execution.admission.place.root,
			rule,
			runner: &job.run.runner,
			scratch: &execution.prepared.folder.scratch,
			settled: &|end| ended(job, execution, end),
			slot: &|| execution.admission.widened(job.run),
			step: execution.step,
			target_dir,
			tree: &job.listing().get().tree,
		})
		.await;
		drop(memory);
		Judged {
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
