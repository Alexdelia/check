use pipeline::{TaskId, TaskSpec};

pub(crate) fn one_by_one(
	mut open_list: Vec<TaskSpec>,
	is_policy: impl Fn(&TaskId) -> bool,
) -> Vec<TaskSpec> {
	open_list.sort_by_key(|task| is_policy(&task.id));
	let mut ordered_list: Vec<TaskSpec> = Vec::new();
	while !open_list.is_empty() {
		let next = open_list
			.iter()
			.position(|task| {
				let is_open = |need: &TaskId| open_list.iter().any(|other| other.id == *need);
				!task.need_list.iter().any(is_open)
			})
			.unwrap_or_default();
		let mut task = open_list.remove(next);
		if let Some(last) = ordered_list.last()
			&& !task.need_list.contains(&last.id)
		{
			task.need_list.push(last.id.clone());
		}
		ordered_list.push(task);
	}
	ordered_list
}
