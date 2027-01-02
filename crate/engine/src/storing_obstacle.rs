use std::collections::BTreeSet;
use std::path::PathBuf;

use capture::LocalFuture;
use setting::Check;

use crate::check_end::Warning;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::judged::Judged;
use crate::left_out::left_out_text;
use crate::shared_package::package_refusal;
use crate::tracing::Tracing;
use crate::unkeyed_input::unkeyed_message;
use crate::unproven_read::needs_a_trace;

const CHANGED_BY_THE_TRACE: &str = "it ran traced, and a program of it behaves otherwise then";
const NO_TRACE: &str = "what it reads is not known: result not stored";

pub(crate) enum Obstacle {
	Moved(BTreeSet<PathBuf>),
	Note(String),
	Told,
	Warning(Warning),
}

pub(crate) fn cause_text(obstacle: Option<&Obstacle>) -> Option<String> {
	match obstacle? {
		Obstacle::Moved(_) => None,
		Obstacle::Note(text) => Some(text.clone()),
		Obstacle::Told => Some(NO_TRACE.to_owned()),
		Obstacle::Warning(warning) => Some(warning.message.clone()),
	}
}

pub(crate) fn not_stored(cause: &str) -> String {
	format!("{cause}: result not stored")
}

pub(crate) fn obstacle(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	judged: &Judged,
) -> Option<Obstacle> {
	judged
		.unkeyed_input_list
		.first()
		.map(|path| warned(unkeyed_message(path, &job.listing().get().tree)))
		.or_else(|| standing_obstacle(job, execution))
}

pub(crate) fn own_change_warning(check: &Check, path: PathBuf) -> Warning {
	let message = not_stored(&format!(
		"changed {path} after it read it",
		path = path.display()
	));
	Warning {
		help: Some(format!(
			"if it does not matter: {left_out}",
			left_out = left_out_text(check, &BTreeSet::from([path]))
		)),
		..Warning::new(message)
	}
}

pub(crate) fn remembered_choice_warning(option: &str) -> Obstacle {
	Obstacle::Warning(Warning {
		help: Some(format!("without {option} the result is stored")),
		..warning_of(&format!("{option} chooses by the last run"))
	})
}

pub(crate) fn standing_obstacle(job: &CheckJob<'_>, execution: &Execution<'_>) -> Option<Obstacle> {
	if let Some(option) = job.planned.remembered_choice() {
		return Some(remembered_choice_warning(option));
	}
	if matches!(execution.prepared.tracing, Tracing::Refused) && needs_a_trace(job.planned) {
		return Some(Obstacle::Told);
	}
	if let Some(cause) = &job.ready.environment.uncompared {
		return Some(Obstacle::Note(not_stored(cause)));
	}
	if let Some(link) = &job.ready.unkeyed {
		return Some(warned(not_stored(&format!(
			"{link} leads to a folder too large to compare",
			link = link.display()
		))));
	}
	if execution.prepared.blind_text.is_some() {
		return Some(Obstacle::Told);
	}
	let is_changed_by_the_trace =
		execution.is_watched(job) && execution.step.trace_report.borrow().has_change();
	is_changed_by_the_trace.then(|| warned(not_stored(CHANGED_BY_THE_TRACE)))
}

pub(crate) fn storing_obstacle<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		match standing_obstacle(job, execution) {
			Some(Obstacle::Note(text)) => Some(text),
			Some(Obstacle::Warning(warning)) => Some(warning.message),
			Some(Obstacle::Told) => execution.prepared.blind_text.clone(),
			Some(Obstacle::Moved(_)) | None => package_refusal(job, execution)
				.await
				.map(|cause| not_stored(&cause)),
		}
	})
}

pub(crate) const fn warned(text: String) -> Obstacle {
	Obstacle::Warning(Warning::new(text))
}

fn warning_of(cause: &str) -> Warning {
	Warning::new(not_stored(cause))
}
