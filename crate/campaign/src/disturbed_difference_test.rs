use crate::answer::Answer;
use crate::difference::Difference;
use crate::difference_kind::DifferenceKind;
use crate::disturbed_difference::disturbed_difference_list;
use crate::step::{Disturbance, DuringEdit, Step, StopSignal, Stopped};
use crate::walk_run::start_step;

fn disturbed(disturbance: Disturbance) -> Step {
	Step {
		disturbance,
		..start_step()
	}
}

fn ended(code: i32, trouble: Option<&str>) -> Answer {
	Answer {
		code: Some(code),
		raw: "\n\nthread main panicked\nmore\n".to_owned(),
		trouble: trouble.map(ToOwned::to_owned),
		..Answer::default()
	}
}

#[test]
fn an_edit_during_the_run_excuses_the_content_only() {
	let step = disturbed(Disturbance::Edit(DuringEdit {
		change_list: Vec::new(),
		percent: 50,
	}));
	for (kind, wanted) in [
		(DifferenceKind::NoAnswer, DifferenceKind::NoAnswer),
		(DifferenceKind::Contradiction, DifferenceKind::Contradiction),
		(DifferenceKind::NoRoom, DifferenceKind::NoRoom),
		(DifferenceKind::NoPlain, DifferenceKind::NoPlain),
		(DifferenceKind::WrongPass, DifferenceKind::ChangedDuring),
		(DifferenceKind::FalseFail, DifferenceKind::ChangedDuring),
		(DifferenceKind::MissedTest, DifferenceKind::ChangedDuring),
		(DifferenceKind::Refused, DifferenceKind::ChangedDuring),
	] {
		let found = disturbed_difference_list(&step, &ended(1, None), Some(true), |_| {
			vec![Difference::new(kind, None, "KO".to_owned())]
		});
		assert_eq!(found.len(), 1, "{kind:?}");
		assert_eq!(found[0].kind, wanted, "{kind:?}");
	}
}

#[test]
fn an_edit_after_the_end_of_the_run_tells_nothing_about_the_content() {
	let step = disturbed(Disturbance::Edit(DuringEdit {
		change_list: Vec::new(),
		percent: 50,
	}));
	let found = disturbed_difference_list(&step, &ended(1, None), Some(false), |_| {
		[
			DifferenceKind::Contradiction,
			DifferenceKind::FalseFail,
			DifferenceKind::NoAnswer,
			DifferenceKind::Refused,
			DifferenceKind::WrongPass,
		]
		.map(|kind| Difference::new(kind, None, String::new()))
		.into()
	});
	let kind_list: Vec<DifferenceKind> = found.iter().map(|difference| difference.kind).collect();
	assert_eq!(
		kind_list,
		[DifferenceKind::Contradiction, DifferenceKind::NoAnswer]
	);
}

#[test]
fn a_stopped_run_ends_by_the_signal_or_answers() {
	let kind_list = |signal, answer: &Answer| -> Vec<DifferenceKind> {
		let stop = Disturbance::Stop(Stopped {
			percent: 50,
			signal,
		});
		disturbed_difference_list(&disturbed(stop), answer, Some(true), |_| {
			vec![Difference::new(
				DifferenceKind::WrongPass,
				None,
				String::new(),
			)]
		})
		.iter()
		.map(|found| found.kind)
		.collect()
	};
	let unread = Some("no readable document");
	for signal in [StopSignal::Interrupt, StopSignal::Terminate] {
		for code in [130_i32, 143_i32] {
			assert_eq!(kind_list(signal, &ended(code, unread)), []);
		}
		for code in [0_i32, 1_i32, 101_i32, 137_i32] {
			assert_eq!(
				kind_list(signal, &ended(code, unread)),
				[DifferenceKind::NoAnswer]
			);
		}
		assert_eq!(
			kind_list(signal, &ended(0, None)),
			[DifferenceKind::WrongPass]
		);
	}
	assert_eq!(kind_list(StopSignal::Kill, &ended(137, unread)), []);
	assert_eq!(
		kind_list(StopSignal::Kill, &ended(130, unread)),
		[DifferenceKind::NoAnswer]
	);
}

#[test]
fn a_crash_after_a_signal_is_told_with_its_code_and_first_line() {
	let step = disturbed(Disturbance::Stop(Stopped {
		percent: 50,
		signal: StopSignal::Terminate,
	}));
	let found =
		disturbed_difference_list(&step, &ended(101, Some("no document")), Some(true), |_| {
			Vec::new()
		});
	assert_eq!(
		found[0].detail,
		"exit 101 after SIGTERM: thread main panicked"
	);
}
