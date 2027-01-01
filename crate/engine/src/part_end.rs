use capture::StepEnd;
use trace::Part;

const CUT_SHORT: &str = "the command did not come to its own end";

pub(crate) fn part_list_after(mut part_list: Vec<Part>, end: &StepEnd) -> Vec<Part> {
	let has_ended_by_itself = matches!(end, StepEnd::Ran(known) if known.code.is_some());
	if !has_ended_by_itself {
		for part in &mut part_list {
			part.cut_short(CUT_SHORT);
		}
	}
	part_list
}
