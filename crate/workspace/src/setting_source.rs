use environment::Caller;
use tree::{Git, WorktreeListing};

use crate::project_reader::setting_text;
use crate::setting_choice::{ChosenSetting, SettingChoice};
use crate::target_tree::tracked;
use crate::{OpenError, Target, View};

const INDEX_VARIABLE: &str = "GIT_INDEX_FILE";

#[derive(Debug)]
pub(crate) struct SettingSource<'source> {
	pub chosen: ChosenSetting,
	pub view: View<'source>,
}

impl<'source> SettingSource<'source> {
	pub(crate) fn of(
		choice: &SettingChoice<'source>,
		staged: Option<&'source WorktreeListing>,
	) -> Result<Self, OpenError> {
		if let Some(listing) = staged {
			let view = View {
				is_disk: false,
				listing,
				..choice.view
			};
			let chosen = SettingChoice { view, ..*choice }.chosen()?;
			if !matches!(setting_text(&view, &chosen.file.path), Ok(None)) {
				return Ok(Self { chosen, view });
			}
		}
		Ok(Self {
			chosen: choice.chosen()?,
			view: choice.view,
		})
	}
}

pub(crate) fn staged_beside_message(
	git: Option<&Git<'static>>,
	caller: &Caller,
	target: &Target,
) -> Option<WorktreeListing> {
	if !matches!(target, Target::Message(_)) {
		return None;
	}
	let index_file = caller
		.variable(INDEX_VARIABLE)
		.filter(|value| !value.is_empty())
		.map(|value| caller.directory.join(value));
	git?.index_tree(index_file.as_deref()).ok().map(tracked)
}
