use std::collections::BTreeMap;

use workspace::{BaseDefinition, BaseRule, OpenErrorKind, OpenRequest, Target};

use crate::sandbox::{PLAIN, Sandbox, based, targeted, worktree};

const NO_BASE: &str = "no base found, everything is checked: base = \"origin/main\" in check.toml";

fn branched(setting: &str) -> Sandbox {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", setting);
	sandbox.commit("first");
	sandbox.run(&["checkout", "--quiet", "-b", "side"]);
	sandbox
}

fn changed_map(definition: BaseDefinition) -> BTreeMap<String, String> {
	match definition {
		BaseDefinition::Changed(definition_map) => definition_map,
		other @ (BaseDefinition::Same | BaseDefinition::Unknown) => panic!("{other:?}"),
	}
}

#[test]
fn same_setting_has_the_same_definition() {
	let sandbox = branched(PLAIN);
	sandbox.write("a.txt", "a");
	sandbox.commit("second");

	let workspace = sandbox.ready(&worktree());
	let base = workspace.base.unwrap();

	assert_eq!(base.definition, BaseDefinition::Same);
	assert_eq!(base.name, "main");
	assert_eq!(base.commit.to_string(), sandbox.git(&["rev-parse", "main"]));
	assert_eq!(workspace.listing.tree.difference(&base.tree).len(), 1);
	assert!(!workspace.shell_changed);
}

#[test]
fn changed_setting_gives_the_definitions_of_the_base() {
	let sandbox = branched(PLAIN);
	let before = sandbox.ready(&worktree()).project.check_list[0].definition();
	sandbox.write("check.toml", "[check.a]\ncommand = [\"false\"]\n");

	let workspace = sandbox.ready(&worktree());
	let definition_map = changed_map(workspace.base.unwrap().definition);

	assert_eq!(definition_map, BTreeMap::from([("a".to_owned(), before)]));
	assert_ne!(
		workspace.project.check_list[0].definition(),
		definition_map["a"]
	);
}

#[test]
fn changed_extended_file_is_a_changed_setting() {
	let sandbox = branched("extend = [\"dx/base.toml\"]\n");
	sandbox.write("dx/base.toml", PLAIN);
	sandbox.commit("extended");
	sandbox.run(&["branch", "--force", "main"]);
	sandbox.write("dx/base.toml", "[check.b]\ncommand = [\"true\"]\n");

	let base = sandbox.ready(&worktree()).base.unwrap();

	assert!(changed_map(base.definition).contains_key("a"));
}

#[test]
fn definition_that_depends_on_another_file_is_compared_too() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", "preset = [\"rustfmt\"]\n");
	sandbox.write("src/lib.rs", "");
	sandbox.write(
		"Cargo.toml",
		"[package]\nname = \"a\"\nedition = \"2021\"\n",
	);
	sandbox.commit("first");
	sandbox.run(&["checkout", "--quiet", "-b", "side"]);
	sandbox.write(
		"Cargo.toml",
		"[package]\nname = \"a\"\nedition = \"2024\"\n",
	);

	let base = sandbox.ready(&worktree()).base.unwrap();

	assert!(changed_map(base.definition)["rustfmt"].contains("2021"));
}

#[test]
fn setting_the_base_does_not_have_or_that_is_broken_there_is_unknown() {
	for base_text in [None, Some("[check.a]\nfrom_a_newer_version = 1\n")] {
		let sandbox = Sandbox::new();
		if let Some(text) = base_text {
			sandbox.write("check.toml", text);
		}
		sandbox.commit("first");
		sandbox.run(&["checkout", "--quiet", "-b", "side"]);
		sandbox.write("check.toml", PLAIN);

		let base = sandbox.ready(&worktree()).base.unwrap();

		assert_eq!(base.definition, BaseDefinition::Unknown);
	}
}

#[test]
fn configured_base_that_was_deleted_is_a_setting_error() {
	let sandbox = branched("base = \"develop\"\n\n[check.a]\ncommand = [\"true\"]\n");
	sandbox.run(&["branch", "develop"]);
	assert_eq!(sandbox.ready(&worktree()).base.unwrap().name, "develop");
	sandbox.run(&["branch", "--delete", "--force", "develop"]);

	let error = sandbox.error(&worktree());

	assert_eq!(error.kind, OpenErrorKind::Setting);
	assert_eq!(error.message, "base 'develop' is unknown to git");
	assert_eq!(
		error.help.as_deref(),
		Some("git fetch, or change base in check.toml")
	);
}

#[test]
fn no_base_at_all_is_told_once_and_only_off_the_default_branch() {
	let sandbox = branched(PLAIN);
	sandbox.run(&["branch", "--delete", "--force", "main"]);

	let workspace = sandbox.ready(&worktree());
	assert!(workspace.base.is_none());
	assert_eq!(workspace.warning_list, [NO_BASE]);

	for request in [
		based(BaseRule::Remote),
		targeted(Target::Message("message".into())),
	] {
		let quiet = sandbox.ready(&request);
		assert!(quiet.base.is_none());
		assert_eq!(quiet.warning_list, [""; 0]);
	}
}

#[test]
fn base_without_a_common_commit_is_told() {
	let sandbox = branched("base = \"main\"\n\n[check.a]\ncommand = [\"true\"]\n");
	sandbox.run(&["checkout", "--quiet", "--orphan", "alone"]);
	sandbox.commit("alone");
	let expected = "no common commit with base 'main', everything is checked";

	assert_eq!(sandbox.ready(&worktree()).warning_list, [expected]);
	let asked = sandbox.ready(&based(BaseRule::Revision("main".to_owned())));
	assert_eq!(asked.warning_list, [expected]);
	assert!(asked.base.is_none());
}

#[test]
fn commit_its_base_already_contains_is_compared_with_its_first_parent() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	sandbox.write("a.txt", "a");
	sandbox.commit("second");
	sandbox.commit("third");

	let second = sandbox.ready(&targeted(Target::Commit("HEAD~1".to_owned())));
	let base = second.base.unwrap();
	assert_eq!(base.name, "HEAD~1^");
	assert_eq!(
		base.commit.to_string(),
		sandbox.git(&["rev-parse", "HEAD~2"])
	);
	assert_eq!(second.listing.tree.difference(&base.tree).len(), 1);

	let root = sandbox.ready(&targeted(Target::Commit("HEAD~2".to_owned())));
	assert!(root.base.is_none());
	assert_eq!(root.warning_list, [""; 0]);
}

#[test]
fn head_is_the_base_of_a_hook() {
	let sandbox = branched(PLAIN);
	sandbox.commit("second");

	let workspace = sandbox.ready(&OpenRequest {
		base: BaseRule::Head,
		target: Target::Index(None),
		..OpenRequest::default()
	});
	let base = workspace.base.unwrap();

	assert_eq!(base.name, "HEAD");
	assert_eq!(Some(base.commit), workspace.head);
}

#[test]
fn remote_base_ignores_a_local_branch() {
	let sandbox = branched(PLAIN);
	let pushed = sandbox.git(&["rev-parse", "HEAD"]);
	sandbox.run(&["update-ref", "refs/remotes/origin/main", &pushed]);
	sandbox.commit("merged locally");
	sandbox.run(&["branch", "--force", "main"]);
	sandbox.commit("last");

	let base = sandbox
		.ready(&OpenRequest {
			base: BaseRule::Remote,
			target: Target::Commit("HEAD".to_owned()),
			..OpenRequest::default()
		})
		.base
		.unwrap();

	assert_eq!(base.name, "origin/main");
	assert_eq!(base.commit.to_string(), pushed);
}

#[test]
fn revision_is_compared_from_the_merge_base_and_keeps_its_name() {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.commit("first");
	let first = sandbox.git(&["rev-parse", "HEAD"]);
	sandbox.run(&["branch", "other"]);
	sandbox.commit("second");
	sandbox.run(&["checkout", "--quiet", "other"]);
	sandbox.commit("on other");
	sandbox.run(&["checkout", "--quiet", "main"]);

	for name in ["other", "HEAD~1", "refs/heads/other"] {
		let workspace = sandbox.ready(&based(BaseRule::Revision(name.to_owned())));
		let base = workspace.base.unwrap();

		assert_eq!(base.name, name);
		assert_eq!(base.commit.to_string(), first);
		assert!(!workspace.is_default_branch);
	}
}

#[test]
fn base_is_found_however_the_setting_spells_it() {
	let sandbox = branched(PLAIN);
	sandbox.run(&["branch", "develop"]);
	sandbox.write("dx/base.toml", "base = \"develop\"\n");
	for setting in [
		format!("\"b\\u0061se\" = \"develop\"\n\n{PLAIN}"),
		format!("extend = [\"dx/base.toml\"]\n\n{PLAIN}"),
	] {
		sandbox.write("check.toml", &setting);

		let base = sandbox.ready(&worktree()).base.unwrap();

		assert_eq!(base.name, "develop", "{setting}");
		assert!(changed_map(base.definition).contains_key("a"));
	}
}
