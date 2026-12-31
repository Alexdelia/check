use crate::action::ActionKind;
use crate::path_use::Moment;
use crate::watch::doubt::{Doubt, Sign};
use crate::watch::finding::Finding;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Effect {
	Looks,
	Moves,
	Permits,
}

impl Effect {
	pub(crate) fn waits_for(self, other: Self) -> bool {
		self == Self::Moves || other != Self::Looks
	}
}

const fn doubt_of(finding: &Finding) -> Option<&Doubt> {
	if let Finding::Doubt(doubt) = finding {
		Some(doubt)
	} else {
		None
	}
}

pub(crate) fn effect_of(finding_list: &[Finding]) -> Effect {
	if finding_list.iter().filter_map(doubt_of).any(moves) {
		Effect::Moves
	} else if finding_list.iter().any(gives_a_mode) {
		Effect::Permits
	} else {
		Effect::Looks
	}
}

fn gives_a_mode(finding: &Finding) -> bool {
	let Finding::Done(action) = finding else {
		return false;
	};
	let moment = Moment::Mode;
	[false, true]
		.map(|follows| ActionKind::Note { follows, moment })
		.contains(&action.kind)
}

fn moves(doubt: &Doubt) -> bool {
	matches!(doubt.sign, Sign::Linked(_))
		|| doubt
			.done
			.iter()
			.any(|action| matches!(action.kind, ActionKind::Rename(_)))
}
