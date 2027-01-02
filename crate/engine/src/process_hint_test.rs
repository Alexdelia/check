use std::time::Duration;

use proc::test_support::scripted_child::ScriptedChild;
use proc::test_support::scripted_runner::ScriptedRunner;
use ui::ChildExit;

use crate::test_support::fake_project::{FakeProject, request};

fn shown(count: usize, second: u64) -> String {
	let project = FakeProject::new();
	project.write(
		"check.toml",
		"[check.odd]\ncommand = [\"odd\"]\nfile = [\"*.txt\"]\ninput = []\n",
	);
	project.tool("odd");
	let mut runner = ScriptedRunner::default();
	for number in 0..count {
		project.write(&format!("{number}.txt"), "a");
		runner = runner.child(
			&["odd"],
			ScriptedChild::default().exit(Duration::from_secs(second), Some(ChildExit::Code(0))),
		);
	}
	project.run(&runner, &request()).out
}

#[test]
fn slow_check_with_1_process_per_file_names_batch() {
	let hint = "help: 20 processes: [check.odd] batch = true, if it takes several files";
	let slow = shown(20, 30);
	assert!(slow.contains(hint), "{slow}");
	let few = shown(19, 30);
	assert!(!few.contains("batch"), "{few}");
}
