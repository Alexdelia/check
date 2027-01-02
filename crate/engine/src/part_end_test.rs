use proc::{End, RunStop, SpawnErrorKind};
use trace::{Part, Reason, Report};
use ui::ChildExit;

use crate::part_end::{RunEnd, part_list_after};

const KEPT: [(bool, bool); 3] = [(true, false), (true, true), (true, false)];
const LOST: [(bool, bool); 3] = [(false, false), (false, true), (false, false)];

const fn exited(exit: Option<ChildExit>) -> End {
	End::Exited(exit)
}

fn found_after(end: Option<RunEnd>) -> Vec<(bool, bool)> {
	let part = |process, number, is_open| Part {
		is_open,
		number,
		process,
		..Part::default()
	};
	let mut report = Report {
		at_work_list: vec![(7, 1)],
		part_list: vec![part(7, 0, false), part(8, 1, true), part(7, 1, false)],
		..Report::not_traced(Reason::Gone, None)
	};
	part_list_after(&mut report, end)
		.iter()
		.map(|known| (known.is_complete(), known.is_open))
		.collect()
}

#[test]
fn end_of_its_own_and_a_stop_keep_what_the_tracer_said() {
	for (stop, end) in [
		(None, exited(Some(ChildExit::Code(0_i32)))),
		(None, exited(Some(ChildExit::Code(1_i32)))),
		(Some(RunStop::Stopped), exited(Some(ChildExit::Signal(15)))),
		(Some(RunStop::Stopped), exited(Some(ChildExit::Code(0_i32)))),
		(Some(RunStop::TimedOut), exited(None)),
	] {
		assert_eq!(found_after(Some((stop, end))), KEPT, "{stop:?} {end:?}");
	}
}

#[test]
fn signal_nobody_sent_leaves_the_parts_at_work_open() {
	for exit in [Some(ChildExit::Signal(9)), None] {
		let found = found_after(Some((None, exited(exit))));
		assert_eq!(found, [(true, false), (true, true), (true, true)]);
	}
}

#[test]
fn run_whose_stop_nobody_told_the_tracer_keeps_nothing() {
	assert_eq!(found_after(None), LOST);
	for (stop, end) in [
		(
			Some(RunStop::OutputLimit),
			exited(Some(ChildExit::Signal(15))),
		),
		(None, End::SpawnFailed(SpawnErrorKind::Other)),
	] {
		assert_eq!(found_after(Some((stop, end))), LOST, "{end:?}");
	}
}
