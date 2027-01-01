use crate::taskless_text;

#[test]
fn text_of_a_task_is_left_out_and_every_other_one_is_there() {
	let text = taskless_text(
		"[env]\n_.source = \"./dx/env.sh\"\n_.file = [\"a.env\"]\n[tasks.build]\nrun = \"cc main.c\"\n[feature.ci.tasks]\nx = \"y.sh\"\n",
	);
	assert_eq!(text.lines().collect::<Vec<_>>(), ["a.env", "./dx/env.sh"]);
	assert_eq!(taskless_text("source dx/env.sh"), "source dx/env.sh");
}
