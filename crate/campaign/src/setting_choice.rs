use std::path::Path;

use crate::change::{Manner, write};
use crate::project::SETTING_FILE;
use crate::random::Random;
use crate::step::StepKind;
use crate::step_choice::{Chosen, StepChoice};
use crate::tree_state::FileState;
use crate::trouble::Attempt;

pub(crate) fn setting_changed(
	choice: &StepChoice<'_>,
	random: &mut Random,
) -> Attempt<Option<Chosen>> {
	let plan = choice.walk.plan;
	let path = Path::new(SETTING_FILE);
	let known = FileState::read(&choice.full(path))?.map(|state| state.content);
	let other_list: Vec<&String> = plan
		.setting
		.iter()
		.chain(plan.variant.iter().map(|variant| &variant.setting))
		.filter(|setting| known.as_deref() != Some(setting.as_bytes()))
		.collect();
	Ok(random.choice(&other_list).map(|setting| {
		let content = (*setting).clone().into_bytes();
		Chosen::new(
			StepKind::Setting,
			SETTING_FILE.to_owned(),
			vec![write(path, content, Manner::InPlace)],
		)
	}))
}
