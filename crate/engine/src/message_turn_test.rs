use pipeline::{TaskId, TaskSpec};

use crate::message_turn::one_by_one;

fn order(task_list: &[(&str, &[&str])]) -> Vec<String> {
	let spec_list = task_list
		.iter()
		.map(|(name, need_list)| TaskSpec {
			id: TaskId::new((*name).to_owned()),
			need_list: need_list
				.iter()
				.map(|need| TaskId::new((*need).to_owned()))
				.collect(),
			weight: 0,
		})
		.collect();
	let policy = TaskId::new("policy".to_owned());
	let ordered_list = one_by_one(spec_list, |id| *id == policy);
	assert!(
		ordered_list
			.windows(2)
			.all(|pair| pair[1].need_list.contains(&pair[0].id))
	);
	ordered_list
		.iter()
		.map(|task| task.id.to_string())
		.collect()
}

#[test]
fn what_judges_a_message_comes_after_what_may_write_it() {
	assert_eq!(
		order(&[("policy", &[]), ("b", &[]), ("a", &[])]),
		["b", "a", "policy"]
	);
	assert_eq!(
		order(&[
			("a", &["policy"]),
			("b", &["c"]),
			("c", &[]),
			("policy", &[])
		]),
		["c", "b", "policy", "a"]
	);
}
