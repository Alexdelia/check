use environment::path_label;
use trace::ChangedName;
use workspace::Workspace;

use crate::used_place::UsedPlace;
use crate::why::GIT_STATE;
use crate::{OnlySeen, Reason, Sight};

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
			ChangedName::Listed(path) | ChangedName::LookedAt(path) | ChangedName::Path(path) => {
				path_label(path, &workspace.root, used_place.home())
			}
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
		.map(|label| {
			let cause = Reason::Input { label, more };
			match sight(changed_list) {
				None => cause,
				Some(sight) => Reason::OnlySeen(OnlySeen {
					cause: Box::new(cause),
					sight,
					way_out: None,
				}),
			}
		})
		.or_else(|| has_other_git_state.then_some(GIT_STATE))
}

fn sight(changed_list: &[ChangedName]) -> Option<Sight> {
	let mut sight_iter = changed_list.iter().map(|name| match name {
		ChangedName::Listed(_) => Some(Sight::Listed),
		ChangedName::LookedAt(_) => Some(Sight::LookedAt),
		ChangedName::Address(_)
		| ChangedName::Path(_)
		| ChangedName::Program(_)
		| ChangedName::Repository => None,
	});
	let first = sight_iter.next()??;
	sight_iter.all(|sight| sight.is_some()).then_some(first)
}
