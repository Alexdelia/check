use std::fs;

use crate::project::Project;
use crate::started::Started;

const COPY_COUNT: usize = 4;
const SETTING: &str = "[check.first]\ncommand = [\"first\"]\nmarker = \"check.toml\"\ninput = [\"n.txt\"]\n\n[check.second]\ncommand = [\"second\"]\nmarker = \"check.toml\"\ninput = [\"k.txt\"]\nafter = [\"first\"]\n";

fn tagged_project() -> Project {
	let project = Project::new(SETTING);
	project.tool(
		"first",
		"read -r number <n.txt; echo go >\"$top/started\"; read -r _ <\"$top/gate_$number\"",
	);
	project.tool("second", "echo run >>\"$top/second.log\"");
	drop(project.fifo("started"));
	project.write("k.txt", "k\n");
	for number in 0..=COPY_COUNT {
		drop(project.fifo(&format!("gate_{number}")));
		project.write("n.txt", &format!("{number}\n"));
		project.commit("n");
		project.git(&["tag", &format!("c{number}")]);
	}
	project.write("n.txt", "dirty\n");
	project.write("k.txt", "dirty\n");
	project
}

#[test]
fn run_that_waits_for_a_copy_of_the_files_holds_no_other_run_up() {
	let project = tagged_project();
	let last = format!("c{COPY_COUNT}");
	let opened = |run: &str, argument_list: &[&str]| {
		let started = Started::new(&project, run, argument_list);
		drop(fs::read(project.path("started")).unwrap());
		started
	};
	let open = |number: usize| {
		fs::write(project.path(&format!("gate_{number}")), "go\n").unwrap();
	};
	let known = opened(
		"known",
		&["run", "full", "--commit", &last, "--name", "first"],
	);
	open(COPY_COUNT);
	assert_eq!(known.end().code, Some(0_i32));

	let commit_run =
		|name: &str| -> [String; 4] { ["run", "full", "--commit", name].map(str::to_owned) };
	let holder_list: Vec<Started> = (0..COPY_COUNT)
		.map(|number| {
			let name = format!("c{number}");
			let argument_list = commit_run(&name);
			opened(&name, &argument_list.each_ref().map(String::as_str))
		})
		.collect();
	let waiter = Started::new(
		&project,
		"waiter",
		&commit_run(&last).each_ref().map(String::as_str),
	);
	drop(project.run("sleep", &["0.4"]));
	for number in 0..COPY_COUNT {
		open(number);
	}

	for holder in holder_list {
		assert_eq!(holder.end().code, Some(0_i32));
	}
	assert_eq!(waiter.end().code, Some(0_i32));
	assert_eq!(project.line_count("second.log"), 1);
}
