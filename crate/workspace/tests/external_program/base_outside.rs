use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use workspace::{BaseDefinition, Target};

use crate::sandbox::{PLAIN, Sandbox, targeted, worktree};

type Preparation = (&'static str, fn(&Sandbox));

fn branched(prepare: impl Fn(&Sandbox)) -> Sandbox {
	let sandbox = Sandbox::new();
	prepare(&sandbox);
	sandbox.commit("first");
	sandbox.run(&["checkout", "--quiet", "-b", "side"]);
	sandbox.write("a.txt", "a");
	sandbox.commit("second");
	sandbox
}

fn definition_list(sandbox: &Sandbox) -> [BaseDefinition; 2] {
	[worktree(), targeted(Target::Commit("HEAD".to_owned()))]
		.map(|request| sandbox.ready(&request).base.unwrap().definition)
}

fn extended_by(name: &str) -> String {
	format!("extend = [\"{name}\"]\n")
}

fn outside_file(sandbox: &Sandbox) -> PathBuf {
	let outside = sandbox.path("outside.toml");
	fs::write(&outside, PLAIN).unwrap();
	outside
}

fn with_ignored_extend(sandbox: &Sandbox) {
	sandbox.write(".gitignore", "own.toml\n");
	sandbox.write("own.toml", PLAIN);
	sandbox.write("check.toml", &extended_by("own.toml"));
}

fn with_ignored_link(sandbox: &Sandbox) {
	sandbox.write(".gitignore", "check.toml\n");
	symlink(outside_file(sandbox), sandbox.root.join("check.toml")).unwrap();
}

fn with_outside_extend(sandbox: &Sandbox) {
	let outside = outside_file(sandbox);
	sandbox.write("check.toml", &extended_by(outside.to_str().unwrap()));
}

fn with_tracked_link_outside(sandbox: &Sandbox) {
	symlink(outside_file(sandbox), sandbox.root.join("check.toml")).unwrap();
}

#[test]
fn source_the_judged_tree_does_not_hold_has_no_known_base() {
	let prepare_list: [Preparation; 4] = [
		("ignored extend", with_ignored_extend),
		("ignored link", with_ignored_link),
		("outside extend", with_outside_extend),
		("tracked link outside", with_tracked_link_outside),
	];
	for (label, prepare) in prepare_list {
		let sandbox = branched(prepare);

		assert_eq!(
			definition_list(&sandbox),
			[BaseDefinition::Unknown, BaseDefinition::Unknown],
			"{label}"
		);
	}
}

#[test]
fn source_only_the_base_names_has_no_known_base_either() {
	let sandbox = branched(with_ignored_extend);
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("third");

	assert_eq!(
		definition_list(&sandbox),
		[BaseDefinition::Unknown, BaseDefinition::Unknown]
	);
}

#[test]
fn source_behind_a_tracked_link_or_a_tracked_extend_is_known() {
	let prepare_list: [Preparation; 2] = [
		("link", |sandbox| {
			sandbox.write("dx/check.toml", PLAIN);
			symlink("dx/check.toml", sandbox.root.join("check.toml")).unwrap();
		}),
		("extend", |sandbox| {
			sandbox.write("dx/base.toml", PLAIN);
			sandbox.write("check.toml", &extended_by("dx/base.toml"));
		}),
	];
	for (label, prepare) in prepare_list {
		let sandbox = branched(prepare);

		assert_eq!(
			definition_list(&sandbox),
			[BaseDefinition::Same, BaseDefinition::Same],
			"{label}"
		);
	}
}
