use environment::path_label;
use trace::ChangedName;
use workspace::Workspace;

use crate::Reason;
use crate::used_place::UsedPlace;
use crate::why::GIT_STATE;

pub(crate) fn recorded_reason(
	changed_list: &[ChangedName],
	workspace: &Workspace,
	used_place: &UsedPlace,
) -> Option<Reason> {
	let mut label_list: Vec<String> = Vec::new();
	let mut has_other_git_state = false;
	for name in changed_list {
		let label = match name {
			ChangedName::Address(address) => address.to_string_lossy().into_owned(),
			ChangedName::Path(path) => path_label(path, &workspace.root, used_place.home()),
			ChangedName::Repository => {
				has_other_git_state = true;
				continue;
			}
			ChangedName::Program(program) => {
				format!("program {name}", name = program.to_string_lossy())
			}
		};
		if !label_list.contains(&label) {
			label_list.push(label);
		}
	}
	let more = label_list
		.len()
		.saturating_add(usize::from(has_other_git_state))
		.saturating_sub(1);
	label_list
		.into_iter()
		.next()
		.map(|label| Reason::Input { label, more })
		.or_else(|| has_other_git_state.then_some(GIT_STATE))
}
