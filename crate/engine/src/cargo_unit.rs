use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use capture::{Call, LocalFuture, Step, StepEnd, StepRunner as _, on_thread};
use plan::PlannedCheck;
use rust::{MemberDepth, Membership, UnitShelf};
use trace::{Part, RecordedInput};
use workspace::Workspace;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::judged_listing::JudgedListing;
use crate::start_mark::start_time;

#[derive(Clone)]
pub(crate) struct CargoUnit {
	listing: JudgedListing,
	membership: Arc<Membership>,
	planned: Arc<PlannedCheck>,
	root: PathBuf,
	run_folder_list: Vec<PathBuf>,
	started: SystemTime,
	target_dir: PathBuf,
	workspace: Arc<Workspace>,
}

impl CargoUnit {
	pub(crate) fn name_list(&self) -> Vec<String> {
		self.membership
			.member_list
			.iter()
			.map(|member| member.name.clone())
			.collect()
	}

	pub(crate) fn of<'call>(
		job: &'call CheckJob<'call>,
		execution: &'call Execution<'call>,
		target_dir: PathBuf,
	) -> LocalFuture<'call, Option<Self>> {
		Box::pin(async move {
			let started = start_time(&execution.prepared.folder.scratch).ok()?;
			Some(Self {
				listing: job.listing(),
				membership: Arc::new(membership(job, execution).await?),
				planned: Arc::clone(job.planned),
				root: execution.admission.place.root.clone(),
				run_folder_list: job.run.private_path().into_iter().collect(),
				started,
				target_dir,
				workspace: Arc::clone(&job.run.opened.workspace),
			})
		})
	}

	pub(crate) fn recorded(
		self,
		part_list: Vec<Part>,
	) -> LocalFuture<'static, io::Result<Option<RecordedInput>>> {
		Box::pin(async move {
			on_thread(move || {
				self.with_shelf(|shelf| {
					shelf.record(&part_list, self.started)?;
					Ok(shelf.input(&part_list))
				})
			})
			.await?
		})
	}

	pub(crate) fn settled(&self, is_forced: bool) -> LocalFuture<'static, io::Result<()>> {
		let own = self.clone();
		Box::pin(async move {
			on_thread(move || own.with_shelf(|shelf| shelf.settle(own.started, is_forced))).await?
		})
	}

	pub(crate) fn with_shelf<Output>(&self, act: impl FnOnce(&UnitShelf<'_>) -> Output) -> Output {
		let listing = self.listing.get();
		let view = self.workspace.view_of(listing, &self.root);
		self.planned
			.in_place(&view, &self.run_folder_list, |place| {
				act(&UnitShelf {
					membership: &self.membership,
					place,
					target_dir: &self.target_dir,
					tree: &listing.tree,
				})
			})
	}
}

fn membership<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<Membership>> {
	Box::pin(async move {
		let directory = execution
			.admission
			.place
			.root
			.join(&job.planned.check.directory);
		let depth = if execution.step.tracer.is_some() {
			MemberDepth::Name
		} else {
			MemberDepth::Graph
		};
		let plain = Call::new("cargo", directory).argument_list(depth.argument_list());
		let call = execution
			.prepared
			.env_list
			.iter()
			.fold(plain.env_clear(), |known, (name, value)| {
				known.env(name, value)
			});
		match execution.step.run(Step::new("member", call)).await {
			StepEnd::Ran(captured) if captured.passed() => Membership::read(&captured.stdout),
			StepEnd::NotStarted(_) | StepEnd::Ran(_) | StepEnd::Stopped | StepEnd::TimedOut(_) => {
				None
			}
		}
	})
}
