use std::fs;
use std::iter;
use std::time::Duration;

use crate::check_end::{CheckEnd, Origin, Verdict};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::execution::Execution;
use crate::step_record::StepRecord;

const STORED_HEAD: &str = "stored result\n";

pub(crate) fn log_head(job: &CheckJob<'_>, execution: &Execution<'_>) -> String {
	let variable_list: Vec<String> = execution
		.prepared
		.env_list
		.iter()
		.map(|(name, _)| name.to_string_lossy().into_owned())
		.collect();
	let record_list = execution.step.record_list.borrow();
	iter::once(job.attempt.log_head.clone())
		.chain(record_list.iter().map(step_text))
		.chain([format!(
			"variable: {names}\n",
			names = variable_list.join(" ")
		)])
		.collect()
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
		Verdict::Cut => "cut".to_owned(),
		Verdict::Failed => "failed".to_owned(),
		Verdict::NotRun(reason) => format!("not run: {reason}"),
		Verdict::Passed => "passed".to_owned(),
		Verdict::Skipped(_) => "skipped".to_owned(),
	}
}

pub(crate) fn written(run: &CheckRun<'_>, name: &str, end: CheckEnd) -> CheckEnd {
	if !run.session.has_log() {
		return end;
	}
	let head = match end.log_head.as_str() {
		"" if !end.is_failure() || end.text.is_empty() => return end,
		"" if end.shows_stored || end.origin != Origin::Run => STORED_HEAD,
		head => head,
	};
	let path = run.session.run_dir().join(run.ref_name.log(name));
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
			run.session.log_failed(error);
			end
		}
	}
}
