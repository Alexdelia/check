use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{RecordEnd, RecordedOutcome, RecordedRun};
use trace::Trace;

use crate::check_job::CheckJob;
use crate::execution::Prepared;
use crate::private_folder::CheckFolder;
use crate::step_lane::Tracer;
use crate::workplace::Workplace;

const TRACE_FOLDER: &str = "trace";

pub(crate) fn keep_recorded<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
	prepared: &'call Prepared,
	outcome: RecordedOutcome,
) -> LocalFuture<'call, io::Result<RecordEnd>> {
	Box::pin(async move {
		let Some(tracer) = prepared.tracer.clone() else {
			return Ok(RecordEnd::LeftOut(
				"strace is not on the PATH, what the check reads cannot be recorded".to_owned(),
			));
		};
		let workspace = Arc::clone(&job.run.opened.workspace);
		let store = job.run.opened.store.clone();
		let planned = Arc::clone(job.planned);
		let root = place.root.clone();
		let run_folder_list: Vec<PathBuf> = job.run.private_path().into_iter().collect();
		let started = prepared.started;
		let now = job.run.session.clock().now();
		let directory = root.join(&job.planned.check.directory);
		on_thread(move || {
			let trace = read_trace(&tracer.folder, &directory)?;
			let view = if workspace.is_worktree() {
				workspace.view()
			} else {
				workspace.view_of(&workspace.listing, &root)
			};
			planned.keep_recorded(&RecordedRun {
				now,
				outcome,
				run_folder_list: &run_folder_list,
				started,
				store: &store,
				trace: &trace,
				view: &view,
			})
		})
		.await?
	})
}

pub(crate) fn tracer(job: &CheckJob<'_>, folder: &CheckFolder) -> io::Result<Option<Tracer>> {
	if !job.planned.check.recorded {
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
