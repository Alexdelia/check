use std::io::{self, ErrorKind};

use setting::{Check, Kind, Stage};
use workspace::{Target, Workspace};

use crate::{CheckChoice, PlanOption, SkipReason};

pub(crate) fn chosen_list<'plan>(
	workspace: &'plan Workspace,
	option: &PlanOption,
) -> io::Result<Vec<&'plan Check>> {
	let check_list = &workspace.project.check_list;
	let is_known = |name: &&String| check_list.iter().any(|check| check.name == **name);
	let disabled_list = &workspace.project.disabled_list;
	let unknown = option
		.name_list
		.iter()
		.find(|name| !is_known(name))
		.or_else(|| {
			option
				.skip_list
				.iter()
				.find(|name| !is_known(name) && !disabled_list.contains(name))
		});
	if let Some(name) = unknown {
		return Err(io::Error::new(
			ErrorKind::InvalidInput,
			format!("no check is named '{name}'"),
		));
	}
	let judges_message = is_message_target(workspace);
	Ok(check_list
		.iter()
		.filter(|check| {
			option.choice == CheckChoice::Every || matches!(check.kind, Kind::Format(_))
		})
		.filter(|check| {
			if !option.name_list.is_empty() {
				option.name_list.contains(&check.name)
			} else if judges_message {
				check.stage == Stage::Message
			} else {
				check.stage != Stage::Message && check.stage <= option.stage
			}
		})
		.collect())
}

pub(crate) fn early_skip(
	check: &Check,
	workspace: &Workspace,
	option: &PlanOption,
) -> Option<SkipReason> {
	if option.skip_list.contains(&check.name) {
		Some(SkipReason::Skipped)
	} else if option.offline && check.network {
		Some(SkipReason::Offline)
	} else if is_message_target(workspace) != (check.stage == Stage::Message) {
		Some(SkipReason::NoFile)
	} else {
		None
	}
}

const fn is_message_target(workspace: &Workspace) -> bool {
	matches!(workspace.target, Target::Message(_))
}
