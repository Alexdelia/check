use setting::Project;

use crate::nested_setting::nested_warning;
use crate::setting_choice::ChosenSetting;
use crate::{SettingFile, View};

pub(crate) struct OpenedSetting {
	pub file: SettingFile,
	pub project: Project,
	pub warning_list: Vec<String>,
}

impl OpenedSetting {
	pub(crate) fn new(view: &View<'_>, project: Project, chosen: ChosenSetting) -> Self {
		Self {
			warning_list: chosen
				.warning
				.into_iter()
				.chain(nested_warning(view, &project, &chosen.file))
				.collect(),
			file: chosen.file,
			project,
		}
	}
}
