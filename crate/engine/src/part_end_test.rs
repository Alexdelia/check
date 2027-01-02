use capture::{Captured, StepEnd};
use trace::Part;

use crate::part_end::part_list_after;

fn is_complete_after(end: &StepEnd) -> bool {
	let part_list = part_list_after(vec![Part::default(), Part::default()], end);
	assert_eq!(part_list.len(), 2);
	let is_complete = part_list[0].is_complete();
	assert_eq!(part_list[1].is_complete(), is_complete);
	is_complete
}

fn ran(code: Option<i32>) -> StepEnd {
	StepEnd::Ran(Captured {
		code,
		..Captured::default()
	})
}

#[test]
fn part_is_complete_only_when_its_command_came_to_an_end_of_its_own() {
	assert!(is_complete_after(&ran(Some(0_i32))));
	assert!(is_complete_after(&ran(Some(1_i32))));
	for end in [
		ran(None),
		StepEnd::NotStarted(String::new()),
		StepEnd::Stopped,
		StepEnd::TimedOut(Captured::default()),
	] {
		assert!(!is_complete_after(&end), "{end:?}");
	}
}
