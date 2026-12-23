use crate::{Breakage, FailedUnit, Failure, JudgeEnd, JudgeProgress, Judgment, Subject};

fn judgment(end: JudgeEnd, failed_list: Vec<FailedUnit>) -> Judgment {
	Judgment {
		end,
		failed_list,
		note: None,
		passed_list: Vec::new(),
		text: String::new(),
	}
}

#[test]
fn only_a_judged_run_without_a_failed_unit_passed() {
	let failed = FailedUnit {
		failure: Failure::default(),
		is_proven: true,
		subject: Subject::Project,
	};
	let breakage = Breakage {
		help: None,
		message: "exit 78".to_owned(),
		missing_program: None,
	};
	assert!(judgment(JudgeEnd::Judged, Vec::new()).passed());
	assert!(!judgment(JudgeEnd::Judged, vec![failed]).passed());
	for end in [
		JudgeEnd::Broken(breakage),
		JudgeEnd::Stopped,
		JudgeEnd::TimedOut,
	] {
		assert!(!judgment(end, Vec::new()).passed());
	}
}

#[test]
fn progress_starts_at_nothing() {
	assert_eq!(
		JudgeProgress::default(),
		JudgeProgress {
			done: 0,
			failed: 0,
			total: 0,
		}
	);
}
