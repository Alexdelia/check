use verdict::{Breakage, Failure, JudgeEnd, Judgment};
use workspace::ShellState;

use crate::check_end::{CheckEnd, Verdict, Warning};
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::flight_turn::duration_text;
use crate::machine_load::load_text;
use crate::missing_program::program_help;
use crate::ruling::Outcome;
use crate::step_lane::Refused;
use crate::stopwatch::TimeLimit;
use crate::stored::unjudged_count;

const OUTPUT_LIMIT_MESSAGE: &str = "stopped after 64 MiB of output";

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

pub(crate) fn outcome(judgment: &Judgment, end: &CheckEnd) -> Option<Outcome> {
	let is_of_the_files = match judgment.end {
		JudgeEnd::Broken(_) | JudgeEnd::Judged => !end.is_refused && !end.is_missing_program(),
		JudgeEnd::Stopped | JudgeEnd::TimedOut => false,
	};
	let found = match end.verdict {
		Verdict::Broken(_) => Outcome::Broken,
		Verdict::Failed => Outcome::Failed,
		Verdict::Passed => Outcome::Passed,
		Verdict::Cut | Verdict::NotRun(_) | Verdict::Skipped(_) => return None,
	};
	is_of_the_files.then_some(found)
}

pub(crate) fn timed_out_text(limit: TimeLimit) -> String {
	let silence = match limit {
		TimeLimit::Silent(_) => " without a sign of life",
		TimeLimit::Whole(_) => "",
	};
	let load = load_text().map_or_else(String::new, |text| format!(", {text}"));
	format!(
		"timed out after {duration}{silence}{load}",
		duration = duration_text(limit.duration())
	)
}

pub(crate) fn verdict_end(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	judgment: &Judgment,
) -> CheckEnd {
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
		JudgeEnd::TimedOut => broken(timed_out_text(execution.step.stopwatch.limit())),
	};
	let is_unexplained = !matches!(verdict, Verdict::Passed)
		&& judged
			.finding_list
			.iter()
			.all(|finding| finding.is_guess || (finding.line.is_none() && finding.code.is_none()));
	CheckEnd {
		is_refused: *execution.step.refused.borrow() == Some(Refused::BySystem),
		note: judgment.note.clone(),
		text: judgment.text.clone(),
		verdict,
		warning_list: judgment.remark_list.iter().map(Warning::from).collect(),
		withheld_list: if is_unexplained {
			job.ready.environment.withheld_list(&judgment.text)
		} else {
			Vec::new()
		},
		..judged
	}
}
