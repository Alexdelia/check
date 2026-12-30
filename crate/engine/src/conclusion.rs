use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{RecordEnd, RecordedOutcome};
use setting::CacheRule;
use verdict::{Breakage, Failure, JudgeEnd, Judgment, SharedEnd, SharedState};
use workspace::ShellState;

use crate::check_end::{CheckEnd, Verdict, Warning};
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::flight_turn::duration_text;
use crate::judged::Judged;
use crate::missing_program::program_help;
use crate::moved_input::{moved_input, moved_message};
use crate::recorded::keep_recorded;
use crate::shared_package::{changed_package, moved_package};
use crate::step_lane::Refused;
use crate::stored::{Keeping, unjudged_count};
use crate::unkeyed_input::unkeyed_message;
use crate::untracked_input::untracked_warning;

const OUTPUT_LIMIT_MESSAGE: &str = "stopped after 64 MiB of output";
const SNAPSHOT_HISTORY_MESSAGE: &str =
	"it reads git history, which its copy of the files does not have: result not stored";

pub(crate) fn concluded<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: Judged,
) -> LocalFuture<'call, CheckEnd> {
	Box::pin(async move {
		if job.is_stopped() {
			return job.stopped_end();
		}
		match changed_package(job, execution).await {
			Ok(None) => {}
			Ok(Some(end)) => {
				share(job, &end).await;
				return end;
			}
			Err(error) => {
				return CheckEnd::broken(format!("cannot read the packages it used: {error}"));
			}
		}
		let mut end = verdict_end(job, execution, &judged.judgment);
		end.warning_list.extend(untracked_warning(
			&job.run.opened.workspace,
			job.planned,
			job.ready,
		));
		let guessed = guessed_warning(job, &end);
		end.warning_list.extend(guessed);
		if matches!(judged.judgment.end, JudgeEnd::Judged) && !end.is_broken() {
			return kept(job, execution, judged, end).await;
		}
		share(job, &end).await;
		end
	})
}

fn kept<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: Judged,
	mut end: CheckEnd,
) -> LocalFuture<'call, CheckEnd> {
	Box::pin(async move {
		let place = &execution.admission.place;
		let scratch = &execution.prepared.folder.scratch;
		let moved = moved_input(job, place, scratch, &execution.prepared.stamp).await;
		if let Some(message) = moved_message(moved) {
			end.warning_list.push(Warning::new(message));
			return end;
		}
		match moved_package(job).await {
			Ok(None) => {}
			Ok(Some(label)) => {
				end.warning_list.push(Warning::new(format!(
					"packages of {label} changed during the run: result not stored"
				)));
				return end;
			}
			Err(error) => {
				job.run.warn_cache(&error);
				return end;
			}
		}
		if let Some(cause) = &job.ready.environment.uncompared {
			end.note = Some(format!("{cause}: result not stored"));
			share(job, &end).await;
			return end;
		}
		match unstorable(job, execution, &judged).await {
			Ok(None) => store(job, judged.judgment).await,
			Ok(Some(message)) => end.warning_list.push(Warning::new(message)),
			Err(error) => job.run.warn_cache(&error),
		}
		share(job, &end).await;
		end
	})
}

fn share<'call>(job: &'call CheckJob<'call>, end: &'call CheckEnd) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let state = match &end.verdict {
			Verdict::Broken(breakage) => SharedState::Broken(breakage.message.clone()),
			Verdict::Failed => SharedState::Failed,
			Verdict::Passed => SharedState::Passed,
			Verdict::NotRun(_) | Verdict::Skipped(_) => return,
		};
		let shared = SharedEnd {
			ended: job.run.session.clock().now(),
			finding_list: end.finding_list.clone(),
			state,
			text: end.text.clone(),
		};
		let store = job.run.opened.store.clone();
		let flight = job.ready.flight();
		let written = on_thread(move || store.keep_end(&flight, &shared))
			.await
			.flatten();
		if let Err(error) = written {
			job.run.warn_cache(&error);
		}
	})
}

fn store<'call>(job: &'call CheckJob<'call>, judgment: Judgment) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let keeping = Keeping {
			judgment,
			now: job.run.session.clock().now(),
			planned: Arc::clone(job.planned),
			store: job.run.opened.store.clone(),
		};
		let written = on_thread(move || keeping.keep()).await.flatten();
		if let Err(error) = written {
			job.run.warn_cache(&error);
		}
	})
}

fn unstorable<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	judged: &'call Judged,
) -> LocalFuture<'call, io::Result<Option<String>>> {
	Box::pin(async move {
		if let Some(path) = judged.unkeyed_input_list.first() {
			return Ok(Some(unkeyed_message(
				path,
				&job.run.opened.workspace.listing.tree,
			)));
		}
		if let Some(link) = &job.ready.unkeyed {
			return Ok(Some(format!(
				"{link} leads to a folder too large to compare: result not stored",
				link = link.display()
			)));
		}
		if job.ready.reads_history && execution.admission.place.is_snapshot {
			return Ok(Some(SNAPSHOT_HISTORY_MESSAGE.to_owned()));
		}
		let check = &job.planned.check;
		if !check.recorded || check.cache == CacheRule::Never {
			return Ok(None);
		}
		let place = &execution.admission.place;
		let outcome = if judged.judgment.passed() {
			RecordedOutcome::Passed
		} else {
			RecordedOutcome::Failed
		};
		let recorded = keep_recorded(job, place, execution.prepared, outcome).await?;
		Ok(match recorded {
			RecordEnd::Kept => None,
			RecordEnd::LeftOut(cause) => Some(format!("{cause}: result not stored")),
		})
	})
}

fn verdict_end(job: &CheckJob<'_>, execution: &Execution<'_>, judgment: &Judgment) -> CheckEnd {
	let shell = &job.run.opened.workspace.shell;
	let failure_list: Vec<Failure> = judgment
		.failed_list
		.iter()
		.map(|failed| failed.failure.clone())
		.collect();
	let judged = CheckEnd::judged(&failure_list);
	let unjudged = unjudged_count(job.ready, judgment);
	let verdict = match &judgment.end {
		JudgeEnd::Broken(breakage) => Verdict::Broken(Breakage {
			message: if execution.step.output_limit_reached() {
				OUTPUT_LIMIT_MESSAGE.to_owned()
			} else {
				breakage.message.clone()
			},
			..explained(shell, execution, breakage)
		}),
		JudgeEnd::Judged if execution.step.output_limit_reached() => {
			broken(OUTPUT_LIMIT_MESSAGE.to_owned())
		}
		JudgeEnd::Judged if unjudged > 0 && judgment.failed_list.is_empty() => {
			broken(format!("{unjudged} of its files were not judged"))
		}
		JudgeEnd::Judged => judged.verdict.clone(),
		JudgeEnd::Stopped => broken("its process was stopped by something else".to_owned()),
		JudgeEnd::TimedOut => broken(format!(
			"timed out after {limit}",
			limit = duration_text(execution.step.stopwatch.limit())
		)),
	};
	let is_unexplained = !matches!(verdict, Verdict::Passed)
		&& judged
			.finding_list
			.iter()
			.all(|finding| finding.line.is_none() && finding.code.is_none());
	CheckEnd {
		is_refused: *execution.step.refused.borrow() == Some(Refused::BySystem),
		note: judgment.note.clone(),
		text: judgment.text.clone(),
		verdict,
		withheld_list: if is_unexplained {
			job.ready.environment.withheld_list(&judgment.text)
		} else {
			Vec::new()
		},
		..judged
	}
}

fn guessed_warning(job: &CheckJob<'_>, end: &CheckEnd) -> Option<Warning> {
	let name = job.ready.environment.guessed.as_ref()?;
	end.is_failure().then(|| Warning {
		help: Some("activate the one it needs, or name it .venv".to_owned()),
		message: format!("ran in {name}, the only environment found"),
	})
}

const fn broken(message: String) -> Verdict {
	Verdict::Broken(Breakage {
		help: None,
		message,
		missing_program: None,
	})
}

fn explained(shell: &ShellState, execution: &Execution<'_>, breakage: &Breakage) -> Breakage {
	if let Some(refused) = execution.step.refused.borrow().as_ref() {
		let root = &execution.admission.place.root;
		return Breakage {
			help: match refused {
				Refused::BySystem => None,
				Refused::NotExecutable(path) => Some(format!(
					"chmod +x {path}",
					path = path.strip_prefix(root).unwrap_or(path).display()
				)),
				Refused::WithoutInterpreter(lost) => Some(lost.help(shell)),
			},
			missing_program: match refused {
				Refused::BySystem | Refused::NotExecutable(_) => None,
				Refused::WithoutInterpreter(lost) => Some(lost.name().to_owned()),
			},
			..breakage.clone()
		};
	}
	Breakage {
		help: breakage.help.clone().or_else(|| {
			breakage
				.missing_program
				.as_ref()
				.map(|program| program_help(shell, program))
		}),
		..breakage.clone()
	}
}
