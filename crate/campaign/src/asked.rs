use serde::{Deserialize, Serialize};

use crate::answer::Answer;
use crate::asker::{Asker, moment};
use crate::runner::millisecond;
use crate::step::{Disturbance, Step};
use crate::tree_state::TreeState;
use crate::trouble::Attempt;
use crate::watch::Watch;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Asked {
	pub answer: Answer,
	pub damage: Vec<String>,
	pub disturbed: Vec<Answer>,
	pub is_hit: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct OpenStep {
	pub asked: Asked,
	pub is_from_nothing: bool,
	pub step: Step,
}

impl Asked {
	pub(crate) fn of(asker: Asker<'_>, step: &Step, typical_ms: u64) -> Attempt<(Self, TreeState)> {
		let mut watch = Watch::start(asker.git, asker.plan)?;
		let disturbed = asker.disturbed(&step.disturbance, step.question, typical_ms)?;
		if let Disturbance::Edit(edit) = &step.disturbance {
			watch = watch.expecting(&edit.change_list);
		}
		let mut damage = if step.disturbance == Disturbance::Nothing {
			Vec::new()
		} else {
			watch.damage()?
		};
		let answer = asker.answer(step.question)?;
		damage.extend(watch.damage()?);
		let is_hit = disturbed
			.first()
			.and_then(|first| hit(&step.disturbance, first, typical_ms));
		Ok((
			Self {
				answer,
				damage,
				disturbed,
				is_hit,
			},
			watch.tree(),
		))
	}
}

fn hit(disturbance: &Disturbance, answer: &Answer, typical_ms: u64) -> Option<bool> {
	match disturbance {
		Disturbance::Again | Disturbance::Beside(_) | Disturbance::Nothing => None,
		Disturbance::Edit(edit) => {
			Some(millisecond(moment(typical_ms, edit.percent)) < answer.wall_ms)
		}
		Disturbance::Stop(stopped) => {
			Some(answer.trouble.is_some() || stopped.signal.is_end(answer.code))
		}
	}
}
