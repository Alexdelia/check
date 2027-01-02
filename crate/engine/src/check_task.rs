use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pipeline::{TaskId, TaskSpec};
use plan::PlannedCheck;
use setting::Kind;

use crate::check_book::EndMap;
use crate::kept_check::is_open;

pub(crate) type TaskMap = BTreeMap<TaskId, Vec<Arc<PlannedCheck>>>;

pub(crate) fn spec_list(task_map: &TaskMap) -> Vec<TaskSpec> {
	let task_of = |need: &String| {
		task_map
			.iter()
			.find(|(_, group)| group.iter().any(|planned| planned.check.name == *need))
			.map(|(id, _)| id.clone())
	};
	task_map
		.iter()
		.map(|(id, group)| TaskSpec {
			id: id.clone(),
			need_list: group
				.first()
				.into_iter()
				.flat_map(|planned| planned.check.after_list.iter().filter_map(task_of))
				.collect::<BTreeSet<_>>()
				.into_iter()
				.collect(),
			weight: 0,
		})
		.collect()
}

pub(crate) fn task_map(
	check_list: &[Arc<PlannedCheck>],
	end_map: &EndMap,
	kept_list: &mut Vec<Arc<PlannedCheck>>,
) -> TaskMap {
	let waiting_set = waiting_set(check_list, kept_list);
	kept_list.retain(|planned| !waiting_set.contains(&planned.check.name));
	let mut policy_map: BTreeMap<BTreeSet<String>, Vec<Arc<PlannedCheck>>> = BTreeMap::new();
	let mut task_map = TaskMap::new();
	for planned in check_list {
		let check = &planned.check;
		let is_kept = kept_list.iter().any(|kept| kept.check.name == check.name);
		if is_kept || end_map.contains_key(&check.name) {
			continue;
		}
		if matches!(check.kind, Kind::Policy(_)) && is_open(planned) {
			let need_set = check.after_list.iter().cloned().collect();
			policy_map
				.entry(need_set)
				.or_default()
				.push(Arc::clone(planned));
		} else {
			drop(task_map.insert(TaskId::new(check.name.clone()), vec![Arc::clone(planned)]));
		}
	}
	task_map.extend(
		policy_map
			.into_values()
			.enumerate()
			.map(|(number, group)| (TaskId::new(format!("policy:{number}")), group)),
	);
	task_map
}

fn waiting_set(
	check_list: &[Arc<PlannedCheck>],
	kept_list: &[Arc<PlannedCheck>],
) -> BTreeSet<String> {
	let mut moving_set: BTreeSet<&String> = check_list
		.iter()
		.filter(|planned| is_open(planned))
		.map(|planned| &planned.check.name)
		.collect();
	let mut waiting_set = BTreeSet::new();
	loop {
		let next = kept_list
			.iter()
			.map(|planned| &planned.check)
			.find(|check| {
				!moving_set.contains(&check.name)
					&& check
						.after_list
						.iter()
						.any(|need| moving_set.contains(need))
			});
		let Some(check) = next else {
			return waiting_set;
		};
		let _: bool = moving_set.insert(&check.name);
		let _: bool = waiting_set.insert(check.name.clone());
	}
}
