use std::fs;

use once::Key;
use plan::{Plan, PlanState};
use workspace::Target;

use crate::sandbox::Sandbox;

const SETTING: &str = "[check.each]\ncommand = [\"tool\", \"dx/a.toml\"]\nfile = [\"*.txt\"]\ninput = []\n[check.all]\ncommand = [\"./dx/run.sh\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\"]\n";

fn assert_same_keys(plan: &Plan, sandbox: &Sandbox, expected: [bool; 2]) {
	let workspace = sandbox.workspace(sandbox.target.clone());
	let disk = workspace.disk().unwrap();
	let view = workspace.view_of(&disk, &workspace.root);
	let same: Vec<bool> = plan
		.check_list
		.iter()
		.map(|planned| {
			let PlanState::Ready(ready) = &planned.state else {
				panic!("{planned:?}");
			};
			let key_list: Vec<Option<Key>> =
				ready.run_list.iter().map(|unit| Some(unit.key)).collect();
			planned.key_list(&view).unwrap() == key_list
		})
		.collect();
	assert_eq!(same, expected);
}

fn staged() -> Sandbox {
	let mut sandbox = Sandbox::new(
		SETTING,
		&[
			("a.txt", "a"),
			("b.txt", "b"),
			("dx/a.toml", "1"),
			("dx/run.sh", "1"),
		],
	);
	sandbox.option.full = true;
	sandbox.target = Target::Index(None);
	sandbox
}

#[test]
fn index_is_judged_and_not_the_worktree() {
	let sandbox = staged();
	assert_same_keys(&sandbox.plan(), &sandbox, [true, true]);
	sandbox.pass();
	let passed = ["each passed 2 run []", "all passed 1 run []"];
	assert_eq!(sandbox.outcome(), passed);
	sandbox.write("a.txt", "2");
	sandbox.write("dx/a.toml", "2");
	sandbox.write("dx/run.sh", "2");
	fs::remove_file(sandbox.root.join("b.txt")).unwrap();
	assert_eq!(sandbox.outcome(), passed);
	sandbox.git(&["add", "a.txt"]);
	assert_eq!(
		sandbox.outcome(),
		["each passed 1 run [a.txt]", "all passed 0 run []"]
	);
	sandbox.git(&["add", "dx/a.toml"]);
	assert_eq!(sandbox.outcome()[0], "each passed 0 run [a.txt b.txt]");
}

#[test]
fn staged_script_is_the_program_that_counts() {
	let sandbox = staged();
	sandbox.pass();
	sandbox.write("dx/run.sh", "2");
	assert_eq!(sandbox.outcome()[1], "all passed 1 run []");
	sandbox.git(&["add", "dx/run.sh"]);
	assert_eq!(sandbox.outcome()[1], "all passed 0 run []");
}

#[test]
fn worktree_that_differs_from_the_index_has_other_keys() {
	let change_list: [(&str, [bool; 2]); 4] = [
		("a.txt", [false, false]),
		("dx/a.toml", [false, true]),
		("dx/run.sh", [true, false]),
		("other.md", [true, true]),
	];
	for (name, expected) in change_list {
		let sandbox = staged();
		let plan = sandbox.plan();
		sandbox.write(name, "2");
		assert_same_keys(&plan, &sandbox, expected);
	}
}

#[test]
fn commit_is_judged_and_shares_its_verdicts() {
	let mut sandbox = staged();
	sandbox.target = Target::Commit("main".to_owned());
	sandbox.pass();
	sandbox.write("a.txt", "2");
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
	sandbox.git(&["checkout", "--quiet", "--", "a.txt"]);
	sandbox.target = Target::Worktree;
	assert_eq!(
		sandbox.outcome(),
		["each passed 2 run []", "all passed 1 run []"]
	);
}

#[test]
fn file_that_nobody_staged_is_not_in_the_index() {
	let mut sandbox = staged();
	sandbox.write(
		"check.toml",
		"[check.all]\ncommand = [\"tool\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\", \"local.cfg\"]\n",
	);
	sandbox.commit("local");
	sandbox.pass();
	sandbox.write("local.cfg", "1");
	assert_eq!(sandbox.outcome(), ["all passed 1 run []"]);
	sandbox.target = Target::Worktree;
	assert_eq!(sandbox.outcome(), ["all passed 0 run []"]);
}

#[test]
fn file_ignored_by_git_is_the_same_for_every_target() {
	let mut sandbox = staged();
	sandbox.write(
		"check.toml",
		"[check.all]\ncommand = [\"tool\"]\nmarker = \"check.toml\"\ninput = [\"*.txt\", \"local.cfg\"]\n",
	);
	sandbox.write(".gitignore", "local.cfg\n");
	sandbox.commit("ignore");
	sandbox.write("local.cfg", "1");
	sandbox.pass();
	assert_eq!(sandbox.outcome(), ["all passed 1 run []"]);
	sandbox.target = Target::Worktree;
	assert_eq!(sandbox.outcome(), ["all passed 1 run []"]);
	sandbox.write("local.cfg", "2");
	assert_eq!(sandbox.outcome(), ["all passed 0 run []"]);
	sandbox.target = Target::Index(None);
	assert_eq!(sandbox.outcome(), ["all passed 0 run []"]);
}
