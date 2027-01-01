use crate::answer::{Answer, AnsweredCheck, Status};
use crate::record::StepRecord;
use crate::report_line::{hit_line, log_only_line, stored_line, turn_line};
use crate::step::{Disturbance, Step, StopSignal, Stopped};
use crate::test_support::{answered, failed_end, passed_end};
use crate::truth::PlainMap;
use crate::walk_run::start_step;

fn record(number: u64, is_red: bool, check: AnsweredCheck, is_hit: Option<bool>) -> StepRecord {
	let end = if is_red {
		failed_end(&["a"])
	} else {
		passed_end()
	};
	StepRecord {
		answer: Answer {
			check: vec![check],
			..Answer::default()
		},
		damage: Vec::new(),
		difference: Vec::new(),
		disturbed: Vec::new(),
		flaky: Vec::new(),
		is_from_nothing: false,
		is_hit,
		step: Step {
			disturbance: is_hit.map_or(Disturbance::Nothing, |_| {
				Disturbance::Stop(Stopped {
					percent: 50,
					signal: StopSignal::Kill,
				})
			}),
			number,
			..start_step()
		},
		truth: PlainMap::from([("suite".to_owned(), end)]),
		unsteady: Vec::new(),
		without_truth: Vec::new(),
	}
}

#[test]
fn the_report_counts_what_was_really_tried() {
	let stored = |status| AnsweredCheck {
		cached: true,
		..answered(status, &[])
	};
	let in_log = AnsweredCheck {
		log_only: vec!["a".to_owned()],
		..answered(Status::Failed, &["a"])
	};
	let record_list = [
		record(0, false, stored(Status::Passed), None),
		record(1, true, in_log, Some(true)),
		record(2, true, stored(Status::Failed), Some(false)),
		record(3, false, stored(Status::Passed), None),
		record(4, false, stored(Status::Passed), None),
	];
	assert!(
		turn_line(&record_list).starts_with("from green to red: 1 of 2 steps"),
		"{line}",
		line = turn_line(&record_list)
	);
	assert_eq!(
		stored_line(&record_list),
		"answered from the store: 2 OK, 1 KO\n"
	);
	assert!(
		hit_line(&record_list).contains("1 of 2 signals and 0 of 0 edits"),
		"{line}",
		line = hit_line(&record_list)
	);
	assert!(
		log_only_line(&record_list).contains("1 of 1 answers"),
		"{line}",
		line = log_only_line(&record_list)
	);
	assert_eq!(hit_line(&record_list[..1]), "");
}
