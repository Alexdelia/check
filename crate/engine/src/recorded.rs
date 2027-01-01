use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{RecordEnd, RecordedOutcome, RecordedRun};
use trace::Trace;

use crate::attempt::TraceWish;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::private_folder::CheckFolder;
use crate::step_lane::Tracer;

const TRACE_FOLDER: &str = "trace";

pub(crate) type RunTrace = io::Result<Option<Arc<Trace>>>;

pub(crate) fn keep_recorded<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	trace: Option<Arc<Trace>>,
	outcome: RecordedOutcome,
) -> LocalFuture<'call, io::Result<RecordEnd>> {
	Box::pin(async move {
		let Some(known) = trace else {
			return Ok(RecordEnd::LeftOut(
				"strace is not on the PATH, what the check reads cannot be recorded".to_owned(),
			));
		};
		let workspace = Arc::clone(&job.run.opened.workspace);
		let listing = job.listing();
		let store = job.run.opened.store.clone();
		let planned = Arc::clone(job.planned);
		let root = execution.admission.place.root.clone();
		let run_folder_list: Vec<PathBuf> = job.run.private_path().into_iter().collect();
		let started = execution.prepared.started;
		let now = job.run.session.clock().now();
		on_thread(move || {
			planned.keep_recorded(&RecordedRun {
				now,
				outcome,
				run_folder_list: &run_folder_list,
				started,
				store: &store,
				trace: &known,
				view: &workspace.view_of(listing.get(), &root),
			})
		})
		.await?
	})
}

fn read_trace(folder: &Path, directory: &Path) -> io::Result<Trace> {
	let mut path_list = fs::read_dir(folder)?
		.map(|entry| entry.map(|found| found.path()))
		.collect::<io::Result<Vec<_>>>()?;
	path_list.sort_unstable();
	let mut source: Box<dyn BufRead> = Box::new(io::empty());
	for path in path_list {
		source = Box::new(source.chain(BufReader::new(File::open(path)?)));
	}
	Trace::read(source, directory)
}

pub(crate) fn run_trace<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, RunTrace> {
	Box::pin(async move {
		let Some(tracer) = execution.prepared.tracer.clone() else {
			return Ok(None);
		};
		let directory = execution
			.admission
			.place
			.root
			.join(&job.planned.check.directory);
		on_thread(move || read_trace(&tracer.folder, &directory))
			.await?
			.map(|trace| Some(Arc::new(trace)))
	})
}

pub(crate) fn tracer(
	job: &CheckJob<'_>,
	folder: &CheckFolder,
	wish: TraceWish,
) -> io::Result<Option<Tracer>> {
	if !job.planned.check.recorded && wish != TraceWish::Proof {
		return Ok(None);
	}
	let Some(program) = job.run.tracer() else {
		return Ok(None);
	};
	let place = folder.scratch.join(TRACE_FOLDER);
	fs::create_dir_all(&place)?;
	Ok(Some(Tracer {
		folder: place,
		program,
	}))
}
