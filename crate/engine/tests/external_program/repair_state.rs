use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::PathBuf;

use workspace::CacheFolder;

use crate::project::Project;

const DEAD: &str = ".check-4294967295-abcdef";
const STYLED: &str = "
if grep -q lower style.conf 2>/dev/null; then style=,,; else style=^^; fi
for file in \"$@\"; do
	text=$(<\"$file\")
	if [[ $style == ,, ]]; then text=${text,,}; else text=${text^^}; fi
	printf '%s\\n' \"$text\" >\"$file\"
done
";

fn draft_folder(project: &Project) -> PathBuf {
	CacheFolder::new(project.path("cache"))
		.repository(&project.root().join(".git"))
		.path
		.join("draft")
}

fn styled(setting: &str) -> Project {
	let project = Project::new(setting);
	project.tool("styled", STYLED);
	project.write("style.conf", "lower\n");
	project.write("a.txt", "Mixed\n");
	project
}

fn text(project: &Project, name: &str) -> String {
	fs::read_to_string(project.root().join(name)).unwrap()
}

#[test]
fn repair_after_a_stored_failure_reads_the_declared_configuration() {
	let setting =
		"[check.style]\nformat = [\"styled\"]\nfile = [\"*.txt\"]\ninput = [\"style.conf\"]\n";
	let project = styled(setting);
	assert_eq!(project.code(&["run", "full"]), 1_i32);

	let repaired = project.shown(&["run", "full", "fix"]);

	assert_eq!(text(&project, "a.txt"), "mixed\n", "{repaired}");
	assert!(repaired.ends_with("exit Some(0)\n"), "{repaired}");
}

#[test]
fn hook_after_a_stored_failure_reads_the_declared_configuration() {
	let setting = "[hook]\nfix = true\n\n[check.style]\nformat = [\"styled\"]\nfile = [\"*.txt\"]\ninput = [\"style.conf\"]\n";
	let project = styled(setting);
	project.git(&["add", "--all"]);
	assert_eq!(project.code(&["run", "staged"]), 1_i32);

	assert_eq!(project.code(&["hook", "pre-commit"]), 0_i32);

	assert_eq!(project.blob(":a.txt"), "mixed\n");
	assert_eq!(text(&project, "a.txt"), "mixed\n");
}

#[test]
fn formatter_that_is_a_script_of_the_project_starts() {
	let project = Project::new(
		"[check.style]\nformat = [\"{root}/dx/styled\"]\nfile = [\"*.txt\"]\ninput = [\"dx/styled\", \"style.conf\"]\n",
	);
	project.tool("styled", STYLED);
	project.write("style.conf", "lower\n");
	project.write("a.txt", "Mixed\n");
	fs::create_dir_all(project.root().join("dx")).unwrap();
	let _: u64 = fs::copy(project.path("bin/styled"), project.root().join("dx/styled")).unwrap();

	let repaired = project.shown(&["run", "full", "fix"]);

	assert_eq!(text(&project, "a.txt"), "mixed\n", "{repaired}");
}

#[test]
fn draft_of_a_killed_run_is_never_judged_and_goes_with_the_next_run() {
	let project = Project::new("preset = [\"final-newline\"]\n");
	project.write("sub/a.txt", "good\n");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	let draft = project.root().join("sub").join(DEAD);
	fs::write(&draft, "no end").unwrap();
	assert_eq!(project.code(&["run", "full"]), 1_i32);
	assert!(draft.exists());

	let page = draft_folder(&project).join("4294967295-0");
	fs::create_dir_all(page.parent().unwrap()).unwrap();
	fs::write(&page, format!("{draft}\0", draft = draft.display())).unwrap();
	assert_eq!(project.code(&["run", "full"]), 0_i32);

	assert!(!draft.exists());
	assert!(!page.exists());
	assert_eq!(text(&project, "sub/a.txt"), "good\n");
}

#[test]
fn file_with_other_hard_links_is_named_and_left() {
	let project = Project::new("preset = [\"final-newline\"]\n");
	project.write("a.txt", "no end");
	fs::hard_link(project.root().join("a.txt"), project.path("other")).unwrap();

	let shown = project.shown(&["run", "full", "fix"]);

	assert!(
		shown.contains("not repaired: a.txt has other hard links"),
		"{shown}"
	);
	assert!(shown.ends_with("exit Some(1)\n"), "{shown}");
	assert_eq!(
		fs::metadata(project.root().join("a.txt")).unwrap().nlink(),
		2
	);
}

#[test]
fn private_folder_that_others_can_open_is_refused_by_its_path() {
	let project = Project::new("[check.a]\ncommand = [\"true\"]\ninput = [\"**\"]\n");
	let uid = fs::metadata(project.root()).unwrap().uid();
	let folder = project.path(&format!("tmp/check-{uid}.tmp"));
	fs::create_dir_all(&folder).unwrap();
	fs::set_permissions(&folder, Permissions::from_mode(0o777)).unwrap();

	let shown = project.shown(&["run", "full"]);

	assert!(
		shown.contains("is not a folder that only this user can open"),
		"{shown}"
	);
	assert!(
		shown.contains(&format!("TOP/tmp/check-{uid}.tmp")),
		"{shown}"
	);
	assert!(shown.ends_with("exit Some(71)\n"), "{shown}");
}

#[test]
fn unreadable_cache_is_told_by_its_path_and_the_run_goes_on() {
	let project = Project::new("[check.a]\ncommand = [\"true\"]\ninput = [\"**\"]\n");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	let verdict = project.path("cache/verdict");
	fs::set_permissions(&verdict, Permissions::from_mode(0o000)).unwrap();

	let shown = project.shown(&["run", "full"]);
	fs::set_permissions(&verdict, Permissions::from_mode(0o700)).unwrap();

	assert!(
		shown.contains("cannot read the cache TOP/cache/verdict"),
		"{shown}"
	);
	assert!(shown.contains("OK 1|0/1"), "{shown}");
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
}
