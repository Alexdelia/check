use crate::answer::Answer;
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::step::{Disturbance, Question, Step, StopSignal};

const KILLED: i32 = 137;
const SHOWN_LENGTH: usize = 200;

pub(crate) fn disturbed_difference_list<F>(
	step: &Step,
	answer: &Answer,
	is_hit: Option<bool>,
	judged: F,
) -> Vec<Difference>
where
	F: FnOnce(Question) -> Vec<Difference>,
{
	let beside = if step.question == Question::Commit {
		Question::Staged
	} else {
		step.question
	};
	match &step.disturbance {
		Disturbance::Again => judged(step.question),
		Disturbance::Beside(_) => judged(beside),
		Disturbance::Edit(_) => judged(step.question)
			.into_iter()
			.filter(|found| is_hit != Some(false) || !is_of_content(found))
			.map(of_edit)
			.collect(),
		Disturbance::Nothing => Vec::new(),
		Disturbance::Stop(stopped) if stopped.signal.is_end(answer.code) => Vec::new(),
		Disturbance::Stop(_) if answer.trouble.is_none() => judged(beside),
		Disturbance::Stop(stopped) => vec![Difference::new(
			DifferenceKind::NoAnswer,
			None,
			unstopped_text(stopped.signal, answer),
		)],
	}
}

const fn is_of_content(found: &Difference) -> bool {
	let is_of_run = matches!(
		found.kind,
		DifferenceKind::Contradiction | DifferenceKind::NoAnswer | DifferenceKind::NoRoom
	);
	let is_refusal = matches!(found.kind, DifferenceKind::Refused);
	is_refusal || (found.kind.is_about_check() && !is_of_run)
}

fn of_edit(found: Difference) -> Difference {
	if !is_of_content(&found) {
		return found;
	}
	let detail = if found.kind == DifferenceKind::WrongPass {
		"OK for files that are red after the edit".to_owned()
	} else {
		format!(
			"looks like {known} against the files after the edit: {detail}",
			detail = found.detail,
			known = found.kind.text()
		)
	};
	Difference {
		detail,
		kind: DifferenceKind::ChangedDuring,
		..found
	}
}

fn unstopped_text(signal: StopSignal, answer: &Answer) -> String {
	if answer.code == Some(KILLED) {
		return "did not stop after the signal".to_owned();
	}
	let end = answer
		.code
		.map_or_else(|| "killed".to_owned(), |code| format!("exit {code}"));
	let line = answer
		.raw
		.lines()
		.map(str::trim)
		.find(|line| !line.is_empty())
		.unwrap_or("no output");
	format!(
		"{end} after {signal}: {line}",
		line = line.chars().take(SHOWN_LENGTH).collect::<String>(),
		signal = signal.text()
	)
}
