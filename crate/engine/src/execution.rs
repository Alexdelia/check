use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use capture::{LocalFuture, on_thread};
use environment::PackageState;
use jiff::Timestamp;
use setting::Kind;
use tree::Git;

use crate::admission::Admission;
use crate::attempt::{AttemptEnd, TraceWish};
use crate::blind_copy::blind_text;
use crate::build_cut::BuildCut;
use crate::cargo_folder::cargo_folder;
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::check_log::log_head;
use crate::crate_step::{prepared_variable_list, unprepared};
use crate::folder_watch::FolderWatch;
use crate::input_stamp::InputStamp;
use crate::judged::judged;
use crate::leader_start::LeaderStart;
use crate::private_folder::CheckFolder;
use crate::progress::ProgressView;
use crate::renewal::{is_outdated, renewed_at_once};
use crate::run_conclusion::concluded;
use crate::shared_package::{package_state, refused_package};
use crate::start_mark::start_time;
use crate::step_lane::StepLane;
use crate::stopwatch::Stopwatch;
use crate::tracing::{Tracer, Tracing, build_tracer, tracing};
use crate::unit_flow::{UnitFlow, judged_beside_store};

pub(crate) struct Prepared {
	pub blind_text: Option<String>,
	pub build_tracer: Option<Tracer>,
	pub env_list: Vec<(OsString, OsString)>,
	pub folder: CheckFolder,
	pub folder_watch: Arc<FolderWatch>,
	pub package_state: Option<PackageState>,
	pub stamp: Arc<InputStamp>,
	pub started: Timestamp,
	pub target_dir: Option<PathBuf>,
	pub tracing: Tracing,
}

pub(crate) struct Execution<'run> {
	pub admission: &'run Admission<'run>,
	pub flow: &'run UnitFlow,
	pub prepared: &'run Prepared,
	pub progress: &'run ProgressView<'run>,
	pub step: &'run StepLane<'run>,
}

impl Execution<'_> {
	pub(crate) fn is_watched(&self, job: &CheckJob<'_>) -> bool {
		self.prepared.tracing.tracer().is_some() && !job.planned.check.recorded
	}
}

pub(crate) fn executed<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission<'call>,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		let clock = job.run.session.clock();
		let begun = clock.elapsed();
		let executing = &job.run.executing;
		executing.set(executing.get().saturating_add(1));
		if let Some(row) = job.row {
			row.started();
		}
		let end = allowed(job, admission).await.unwrap_or_else(|error| {
			AttemptEnd::ended(CheckEnd::refused(format!(
				"cannot prepare the folder of the check: {error}"
			)))
		});
		executing.set(executing.get().saturating_sub(1));
		timed(end, clock.elapsed().saturating_sub(begun))
	})
}

fn allowed<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission<'call>,
) -> LocalFuture<'call, io::Result<AttemptEnd>> {
	Box::pin(async move {
		let place = &admission.place;
		if let Some(end) = unprepared(job, place).await {
			return Ok(end);
		}
		if let Some(refused) = refused_package(job, place).await? {
			return Ok(AttemptEnd::ended(refused));
		}
		let prepared = prepared(job, admission, job.attempt.trace).await?;
		if is_outdated(job, place, &prepared.stamp) {
			return Ok(renewed_at_once(job, job.attempt.clone(), place.kind).await);
		}
		Ok(performed(job, admission, &prepared).await)
	})
}

fn performed<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission<'call>,
	prepared: &'call Prepared,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		tell_start(job, admission);
		let stopwatch = Stopwatch::new(job.run.session.clock(), job.timeout());
		let step = step_lane(job, admission, prepared, &stopwatch);
		let progress = ProgressView::new(job.run.session.clock(), job.row);
		settled(
			job,
			&Execution {
				admission,
				flow: &UnitFlow::new(),
				prepared,
				progress: &progress,
				step: &step,
			},
		)
		.await
	})
}

fn folder_watch<'call>(
	job: &'call CheckJob<'call>,
	root: PathBuf,
	started: SystemTime,
) -> LocalFuture<'call, io::Result<Arc<FolderWatch>>> {
	Box::pin(async move {
		if !job.is_writer() || cargo_folder(&job.planned.check).is_some() {
			return Ok(Arc::default());
		}
		let planned = Arc::clone(job.planned);
		let workspace = Arc::clone(&job.run.opened.workspace);
		let listing = job.listing();
		on_thread(move || {
			let folder_set =
				planned.watched_folder_set(&workspace.view_of(listing.get(), &root))?;
			let git_dir = workspace.git.as_ref().map(Git::git_dir);
			Ok(Arc::new(FolderWatch::of(
				&root, git_dir, folder_set, started,
			)))
		})
		.await?
	})
}

pub(crate) fn prepared<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission<'call>,
	wish: TraceWish,
) -> LocalFuture<'call, io::Result<Prepared>> {
	Box::pin(async move {
		let environment = &job.ready.environment;
		let folder = job.run.check_folder(&environment.link_list).await?;
		let target_dir = job.target_dir(admission);
		let root = &admission.place.root;
		let own_list = environment.variable_list(&folder.place(root));
		let prepared_list = prepared_variable_list(job, &admission.place, &own_list);
		let env_list = own_list
			.into_iter()
			.chain(prepared_list)
			.chain(job.cargo_variable_list(admission.held(), target_dir.as_ref()))
			.collect();
		let package_state = package_state(job, &admission.place).await?;
		let mark = start_time(&folder.scratch)?;
		Ok(Prepared {
			blind_text: blind_text(job, &admission.place).await,
			build_tracer: build_tracer(job).await,
			env_list,
			folder_watch: folder_watch(job, root.clone(), mark).await?,
			package_state,
			stamp: stamped(job, root.clone()).await?,
			started: Timestamp::try_from(mark).map_err(io::Error::other)?,
			target_dir,
			tracing: tracing(job, wish).await,
			folder,
		})
	})
}

fn settled<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, AttemptEnd> {
	Box::pin(async move {
		let judged = judged_beside_store(job, execution, judged(job, execution)).await;
		let end = concluded(job, execution, judged).await;
		let head = log_head(job, execution);
		match end {
			AttemptEnd::Again(mut again) => {
				again.attempt.log_head = head;
				AttemptEnd::Again(again)
			}
			AttemptEnd::Ended(mut ended) => {
				ended.log_head = head;
				AttemptEnd::Ended(ended)
			}
		}
	})
}

pub(crate) fn step_lane<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission<'call>,
	prepared: &'call Prepared,
	stopwatch: &'call Stopwatch<'call>,
) -> StepLane<'call> {
	let asks_itself = matches!(job.planned.check.kind, Kind::Test(_));
	let cut = prepared
		.target_dir
		.clone()
		.and_then(|folder| BuildCut::new(&job.planned.check, folder));
	StepLane {
		slot: admission.slot.as_ref().filter(|_| !asks_itself),
		cut: cut.filter(|_| prepared.tracing.tracer().is_none()),
		tracer: prepared.tracing.tracer().or(prepared.build_tracer.as_ref()),
		..StepLane::new(&job.planned.check.name, job.run, job.stop, stopwatch)
	}
}

fn stamped<'call>(
	job: &'call CheckJob<'call>,
	root: PathBuf,
) -> LocalFuture<'call, io::Result<Arc<InputStamp>>> {
	let watched_list: Vec<PathBuf> = [
		&job.ready.input_set,
		&job.ready.shared_set,
		&job.attempt.changed_set,
		&job.attempt.written_set,
	]
	.into_iter()
	.flatten()
	.cloned()
	.collect();
	Box::pin(on_thread(move || {
		Arc::new(InputStamp::of(&root, &watched_list))
	}))
}

pub(crate) fn tell_start(job: &CheckJob<'_>, admission: &Admission<'_>) {
	if admission.lead.is_none() || !job.run.session.has_log() {
		return;
	}
	let start = LeaderStart {
		limit: job.timeout(),
		started: job.run.session.clock().now(),
	};
	if let Err(error) = start.keep(job.run.session.run_dir(), &job.ready.flight()) {
		job.run.session.log_failed(error);
	}
}

fn timed(end: AttemptEnd, duration: Duration) -> AttemptEnd {
	match end {
		AttemptEnd::Again(mut again) => {
			again.duration = duration;
			AttemptEnd::Again(again)
		}
		AttemptEnd::Ended(ended) => AttemptEnd::ended(CheckEnd { duration, ..*ended }),
	}
}
