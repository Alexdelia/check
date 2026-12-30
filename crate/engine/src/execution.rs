use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use capture::LocalFuture;
use environment::PackageState;
use jiff::Timestamp;
use setting::Kind;

use crate::admission::Admission;
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::check_log::logged;
use crate::conclusion::concluded;
use crate::input_stamp::InputStamp;
use crate::judged::judged;
use crate::moved_input::stamped;
use crate::private_folder::CheckFolder;
use crate::progress::ProgressView;
use crate::recorded::tracer;
use crate::shared_package::{package_state, refused_package};
use crate::start_mark::start_time;
use crate::step_lane::{StepLane, Tracer};
use crate::stopwatch::Stopwatch;

pub(crate) struct Prepared {
	pub env_list: Vec<(OsString, OsString)>,
	pub folder: CheckFolder,
	pub package_state: Option<PackageState>,
	pub stamp: InputStamp,
	pub started: Timestamp,
	pub target_dir: Option<PathBuf>,
	pub tracer: Option<Tracer>,
}

pub(crate) struct Execution<'run> {
	pub admission: &'run Admission,
	pub prepared: &'run Prepared,
	pub progress: &'run ProgressView<'run>,
	pub step: &'run StepLane<'run>,
}

pub(crate) fn executed<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission,
) -> LocalFuture<'call, CheckEnd> {
	Box::pin(async move {
		let clock = job.run.session.clock();
		let begun = clock.elapsed();
		let executing = &job.run.executing;
		executing.set(executing.get().saturating_add(1));
		if let Some(row) = job.row {
			row.started();
		}
		let end = allowed(job, admission).await.unwrap_or_else(|error| {
			CheckEnd::refused(format!("cannot prepare the folder of the check: {error}"))
		});
		executing.set(executing.get().saturating_sub(1));
		CheckEnd {
			duration: clock.elapsed().saturating_sub(begun),
			..job.with_stored_failure(end)
		}
	})
}

fn allowed<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission,
) -> LocalFuture<'call, io::Result<CheckEnd>> {
	Box::pin(async move {
		if let Some(refused) = refused_package(job, &admission.place).await? {
			return Ok(refused);
		}
		let prepared = prepared(job, admission).await?;
		Ok(performed(job, admission, &prepared).await)
	})
}

fn performed<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission,
	prepared: &'call Prepared,
) -> LocalFuture<'call, CheckEnd> {
	Box::pin(async move {
		let stopwatch = Stopwatch::new(job.run.session.clock(), job.timeout());
		let asks_itself = matches!(job.planned.check.kind, Kind::Test(_));
		let step = StepLane {
			slot: admission.slot.as_ref().filter(|_| !asks_itself),
			tracer: prepared.tracer.clone(),
			..StepLane::new(&job.planned.check.name, job.run, job.stop, &stopwatch)
		};
		let progress = ProgressView::new(job.run.session.clock(), job.row);
		let execution = Execution {
			admission,
			prepared,
			progress: &progress,
			step: &step,
		};
		let judged = judged(job, &execution).await;
		let end = concluded(job, &execution, judged).await;
		logged(job, &execution, end)
	})
}

pub(crate) fn prepared<'call>(
	job: &'call CheckJob<'call>,
	admission: &'call Admission,
) -> LocalFuture<'call, io::Result<Prepared>> {
	Box::pin(async move {
		let environment = &job.ready.environment;
		let folder = job.run.check_folder(&environment.link_list).await?;
		let target_dir = job.target_dir(admission);
		let root = &admission.place.root;
		let env_list = environment
			.variable_list(&folder.place(root))
			.into_iter()
			.chain(job.cargo_variable_list(admission.held(), target_dir.as_ref()))
			.collect();
		let package_state = package_state(job, &admission.place).await?;
		let started = start_time(&folder.scratch)?;
		let stamp = stamped(job.ready, root).await?;
		Ok(Prepared {
			env_list,
			package_state,
			stamp,
			started: Timestamp::try_from(started).map_err(io::Error::other)?,
			target_dir,
			tracer: tracer(job, &folder)?,
			folder,
		})
	})
}
