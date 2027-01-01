use environment::path_label;
use trace::ChangedName;
use workspace::Workspace;

use crate::Reason;
use crate::recorded_memory::RecordedMemory;
use crate::used_place::UsedPlace;

pub(crate) fn recorded_reason(
	memory: &RecordedMemory,
	workspace: &Workspace,
	used_place: &UsedPlace,
) -> Option<Reason> {
	let mut label_list: Vec<String> = Vec::new();
	for name in memory.changed_name_list(workspace, used_place) {
		let label = match name {
			ChangedName::Address(address) => address.to_string_lossy().into_owned(),
			ChangedName::Path(path) => path_label(&path, &workspace.root, used_place.home()),
			ChangedName::Program(program) => {
				format!("program {name}", name = program.to_string_lossy())
			}
		};
		if !label_list.contains(&label) {
			label_list.push(label);
		}
	}
	let more = label_list.len().saturating_sub(1);
	label_list
		.into_iter()
		.next()
		.map(|label| Reason::Input { label, more })
}
