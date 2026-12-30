use crate::answer::Answer;
use crate::difference::{Difference, DifferenceKind};
use crate::step::{Disturbance, Question, Step, StopSignal};

const KILLED: i32 = 137;

pub(crate) fn disturbed_difference_list<F>(
	step: &Step,
	answer: &Answer,
	judged: F,
) -> Vec<Difference>
where
	F: FnOnce(Question) -> Vec<Difference>,
{
	let one = |kind, detail: &str| vec![Difference::new(kind, None, detail.to_owned())];
	match &step.disturbance {
		Disturbance::Beside(_) if step.question == Question::Commit => judged(Question::Staged),
		Disturbance::Again | Disturbance::Beside(_) => judged(step.question),
		Disturbance::Edit(_) => {
			let is_wrong = judged(step.question)
				.iter()
				.any(|found| found.kind == DifferenceKind::WrongPass);
			if is_wrong {
				one(
					DifferenceKind::ChangedDuring,
					"OK for files that are red after the edit",
				)
			} else {
				Vec::new()
			}
		}
		Disturbance::Nothing => Vec::new(),
		Disturbance::Stop(stopped) => {
			if answer.code == Some(KILLED) && stopped.signal != StopSignal::Kill {
				one(DifferenceKind::NoAnswer, "did not stop after the signal")
			} else if answer.trouble.is_none() && matches!(answer.code, Some(0 | 1)) {
				judged(if step.question == Question::Commit {
					Question::Staged
				} else {
					step.question
				})
			} else {
				Vec::new()
			}
		}
	}
}
