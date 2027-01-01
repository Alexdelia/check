use crate::step::StepKind;
use crate::walk::Walk;

pub(crate) fn weight_list(walk: &Walk<'_>) -> Vec<(usize, StepKind)> {
	let undo_count = walk.undo_stack.count();
	let setting_weight = if walk.red_count == 0 { 4 } else { 40 };
	let when = |is_possible: bool, weight| if is_possible { weight } else { 0 };
	vec![
		(30, StepKind::Mutant),
		(undo_count.saturating_mul(20), StepKind::Undo(0)),
		(undo_count.saturating_mul(12), StepKind::UndoAll),
		(6, StepKind::Several),
		(8, StepKind::NextCommit),
		(3, StepKind::Visit),
		(4, StepKind::Add),
		(5, StepKind::Move),
		(3, StepKind::Remove),
		(6, StepKind::Mode),
		(when(!walk.plan.ignored.is_empty(), 4), StepKind::Ignored),
		(6, StepKind::SameSize),
		(
			when(!walk.plan.variant.is_empty(), setting_weight),
			StepKind::Setting,
		),
		(3, StepKind::Touch),
		(when(!walk.hand_edit_list.is_empty(), 10), StepKind::ByHand),
		(6, StepKind::Editor),
	]
}
