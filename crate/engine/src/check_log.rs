use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::check_end::{CheckEnd, Verdict, Warning};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::execution::Execution;
use crate::step_record::StepRecord;

fn log_path(run_dir: &Path, name: &str) -> PathBuf {
	run_dir.join(format!("{name}.log"))
}

pub(crate) fn logged(job: &CheckJob<'_>, execution: &Execution<'_>, end: CheckEnd) -> CheckEnd {
	let variable_list: Vec<String> = execution
		.prepared
		.env_list
		.iter()
		.map(|(name, _)| name.to_string_lossy().into_owned())
		.collect();
	let record_list = execution.step.record_list.borrow();
	let head = record_list
		.iter()
		.map(step_text)
		.chain([format!(
			"variable: {names}\n",
			names = variable_list.join(" ")
		)])
		.collect::<String>();
	written(job.run, &job.planned.check.name, &head, end)
}

fn second_text(duration: Duration) -> String {
	format!("{second:.3}s", second = duration.as_secs_f64())
}

fn step_text(record: &StepRecord) -> String {
	format!(
		"$ {argv}\nfolder: {folder}\n{end}, {second}\n",
		argv = record.argv,
		end = record.end,
		folder = record.folder.display(),
		second = second_text(record.duration)
	)
}

fn verdict_text(end: &CheckEnd) -> String {
	match &end.verdict {
		Verdict::Broken(breakage) => format!("broken: {message}", message = breakage.message),
		Verdict::Failed => "failed".to_owned(),
		Verdict::NotRun(reason) => format!("not run: {reason}"),
		Verdict::Passed => "passed".to_owned(),
		Verdict::Skipped(_) => "skipped".to_owned(),
	}
}

pub(crate) fn written(run: &CheckRun<'_>, name: &str, head: &str, end: CheckEnd) -> CheckEnd {
	let path = log_path(run.session.run_dir(), name);
	let text = format!(
		"{head}{verdict}\n\n{text}\n",
		text = end.text,
		verdict = verdict_text(&end)
	);
	match fs::write(&path, text) {
		Ok(()) => CheckEnd {
			log: Some(path),
			..end
		},
		Err(error) => {
			run.warn_once(&Warning::new(format!("cannot write a log: {error}")));
			end
		}
	}
}
