use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use pipeline::StopSignal;
use plan::{PlannedCheck, ReadyCheck};
use rewrite::{Companion, FormatRequest, PolicyTask, Reader, Repair, RepairRequest, repair};
use setting::{Kind, ToolFormat};
use tree::ByteRule;
use verdict::Subject;

use crate::attempt::Attempt;
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::companion::companion_list;
use crate::place_reader::{ContentMap, known_reader, target_reader};
use crate::private_folder::CheckFolder;
use crate::step_lane::StepLane;
use crate::stopwatch::Stopwatch;

pub(crate) struct ContentFix<'run> {
	pub check_list: Vec<(&'run Arc<PlannedCheck>, &'run ReadyCheck)>,
	pub disk_map: Option<Arc<ContentMap>>,
	pub run: &'run CheckRun<'run>,
	pub stop: &'run StopSignal,
}

struct FormatFix<'run> {
	companion_list: Vec<Companion>,
	env_list: Vec<(OsString, OsString)>,
	folder: CheckFolder,
	format: &'run ToolFormat,
	planned: &'run Arc<PlannedCheck>,
	stopwatch: Stopwatch<'run>,
	subject_list: Vec<Subject>,
}

impl<'run> ContentFix<'run> {
	fn format_fix<'call>(
		&'call self,
		planned: &'run Arc<PlannedCheck>,
		ready: &'run ReadyCheck,
		format: &'run ToolFormat,
	) -> LocalFuture<'call, io::Result<FormatFix<'run>>> {
		Box::pin(async move {
			let root = &self.run.opened.workspace.root;
			let folder = self.run.check_folder(&ready.environment.link_list).await?;
			let attempt = Attempt::first(self.run.opened.listed);
			let job = CheckJob {
				attempt: &attempt,
				original: planned,
				planned,
				ready,
				row: None,
				run: self.run,
				stop: self.stop,
			};
			let subject_list = self.subject_list(planned, ready);
			Ok(FormatFix {
				companion_list: companion_list(format, ready, root, &subject_list),
				env_list: ready.environment.variable_list(&folder.place(root)),
				folder,
				format,
				planned,
				stopwatch: Stopwatch::new(self.run.session.clock(), job.timeout()),
				subject_list,
			})
		})
	}

	fn original_reader<'call>(
		&'call self,
		fix_list: &'call [FormatFix<'run>],
		policy_list: &'call [PolicyTask],
	) -> LocalFuture<'call, io::Result<Reader>> {
		let subject_list = fix_list
			.iter()
			.flat_map(|fix| fix.subject_list.iter().filter_map(Subject::path));
		let companion_list = fix_list
			.iter()
			.filter(|fix| !fix.format.stdin)
			.flat_map(|fix| {
				fix.companion_list
					.iter()
					.map(|companion| companion.path.as_path())
			});
		let path_set: BTreeSet<PathBuf> = subject_list
			.chain(companion_list)
			.map(Path::to_path_buf)
			.chain(
				policy_list
					.iter()
					.flat_map(|task| task.path_list.iter().cloned()),
			)
			.collect();
		let workspace = Arc::clone(&self.run.opened.workspace);
		let disk_map = self.disk_map.clone().unwrap_or_default();
		Box::pin(async move {
			let path_list: Vec<PathBuf> = path_set
				.into_iter()
				.filter(|path| !disk_map.contains_key(path))
				.collect();
			let other = on_thread(move || target_reader(&workspace, &path_list)).await??;
			Ok(known_reader(disk_map, other))
		})
	}

	pub(crate) fn performed(&self) -> LocalFuture<'_, io::Result<Repair>> {
		Box::pin(async move {
			let mut fix_list = Vec::new();
			for (planned, ready) in &self.check_list {
				if let Kind::Format(format) = &planned.check.kind {
					fix_list.push(self.format_fix(planned, ready, format).await?);
				}
			}
			fix_list.retain(|fix| !fix.subject_list.is_empty());
			let policy_list = self.policy_list();
			if fix_list.is_empty() && policy_list.is_empty() {
				return Ok(Repair::default());
			}
			let step_list: Vec<StepLane<'_>> =
				fix_list.iter().map(|fix| self.step_lane(fix)).collect();
			let held_map: BTreeMap<PathBuf, ByteRule> = self
				.check_list
				.iter()
				.flat_map(|(_, ready)| ready.held_map.clone())
				.collect();
			let root = &self.run.opened.workspace.root;
			let reader = self.original_reader(&fix_list, &policy_list).await?;
			let format_list: Vec<FormatRequest<'_>> = fix_list
				.iter()
				.zip(&step_list)
				.map(|(fix, step)| FormatRequest {
					check: &fix.planned.check,
					companion_list: &fix.companion_list,
					env_list: &fix.env_list,
					format: fix.format,
					permit: &self.run.permit,
					permit_count: self.run.permit_count,
					progress: &|_| {},
					reader: &reader,
					root,
					scratch: &fix.folder.scratch,
					settled: &|_| {},
					step,
					subject_list: &fix.subject_list,
				})
				.collect();
			Ok(repair(&RepairRequest {
				clock: self.run.session.clock(),
				format_list: &format_list,
				held_map: &held_map,
				policy_list: &policy_list,
				reader: &reader,
				thread_count: self.run.permit_count,
			})
			.await)
		})
	}

	fn policy_list(&self) -> Vec<PolicyTask> {
		self.check_list
			.iter()
			.filter_map(|(planned, ready)| match &planned.check.kind {
				Kind::Policy(policy) if policy.repairs() => Some(PolicyTask {
					path_list: self
						.subject_list(planned, ready)
						.iter()
						.filter_map(|subject| subject.path().map(PathBuf::from))
						.collect(),
					policy: policy.clone(),
					state_map: ready.state_map.clone(),
				}),
				Kind::Command(_) | Kind::Format(_) | Kind::Policy(_) | Kind::Test(_) => None,
			})
			.filter(|task| !task.path_list.is_empty())
			.collect()
	}

	fn step_lane<'call>(&'call self, fix: &'call FormatFix<'run>) -> StepLane<'call> {
		StepLane::new(&fix.planned.check.name, self.run, self.stop, &fix.stopwatch)
	}

	fn subject_list(&self, planned: &PlannedCheck, ready: &ReadyCheck) -> Vec<Subject> {
		repair_subject_list(planned, ready)
			.into_iter()
			.filter(|subject| {
				self.disk_map.as_ref().is_none_or(|disk_map| {
					subject
						.path()
						.is_some_and(|path| disk_map.contains_key(path))
				})
			})
			.collect()
	}
}

pub(crate) fn repair_subject_list(planned: &PlannedCheck, ready: &ReadyCheck) -> Vec<Subject> {
	ready
		.failed_list
		.iter()
		.map(|failed| &failed.subject)
		.chain(ready.run_list.iter().map(|unit| &unit.subject))
		.filter(|subject| {
			subject
				.path()
				.is_none_or(|path| !planned.check.file.is_unsure(path))
		})
		.cloned()
		.collect()
}
