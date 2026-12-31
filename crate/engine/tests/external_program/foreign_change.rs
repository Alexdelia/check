use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use insta::assert_snapshot;

use crate::gate::{FORCE, FULL, HOOK, WHOLE, gated_project, saved_note, when_changed};
use crate::project::Project;

const EACH: &str =
	"[check.a]\ncommand = [\"gated\"]\nfile = [\"*.txt\"]\ninput = []\nbatch = true\n";
const PROGRAM_LIST: [&str; 9] = [
	"bash", "cat", "dirname", "git", "mkdir", "mkfifo", "setsid", "sh", "wc",
];

fn without_tracer(project: &mut Project) {
	let folder = project.path("few");
	fs::create_dir_all(&folder).unwrap();
	for name in PROGRAM_LIST {
		if let Some(program) = env::split_paths(&env::var_os("PATH").unwrap())
			.map(|place| place.join(name))
			.find(|path| path.is_file())
		{
			symlink(program, folder.join(name)).unwrap();
		}
	}
	let search_path: Vec<PathBuf> = vec![project.path("bin"), folder];
	project.set("PATH", env::join_paths(search_path).unwrap());
}

#[test]
fn file_that_somebody_saves_costs_1_more_run_and_1_warning() {
	let project = gated_project(WHOLE, "");
	let captured = when_changed(&project, &FULL, 1, &saved_note(&project));

	assert_snapshot!("saved_once", project.masked(&captured));
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn file_that_changes_in_each_run_is_not_blamed_on_the_check_and_gives_no_stored_pass() {
	let project = gated_project(WHOLE, "");
	let captured = when_changed(&project, &FULL, 2, &saved_note(&project));

	assert_snapshot!("saved_in_each_run", project.masked(&captured));
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
}

#[test]
fn file_that_somebody_saved_once_is_no_free_pass_for_the_check() {
	const WRITES: &str = "if grep --quiet new a.txt; then echo \"$$\" >notes.md; fi";
	for (argument_list, case) in [(FULL, "worktree"), (HOOK, "hook")] {
		let project = gated_project(WHOLE, WRITES);
		let saved = when_changed(&project, &FULL, 1, &saved_note(&project));
		assert_eq!(saved.code, Some(0_i32), "{case} {saved:?}");
		project.commit("saved");
		project.write("a.txt", "new\n");
		project.git(&["add", "a.txt"]);
		let shown = project.shown(&argument_list);

		assert!(
			shown.contains("it changed notes.md, which git tracks"),
			"{case} {shown}"
		);
		assert!(shown.ends_with("exit Some(1)\n"), "{case} {shown}");
	}
}

#[test]
fn save_during_the_hook_refuses_no_commit_and_blames_no_check() {
	let project = gated_project(WHOLE, "pwd >>\"$top/place.log\"");
	project.write("a.txt", "b\n");
	project.git(&["add", "a.txt"]);
	let captured = when_changed(&project, &HOOK, 2, &saved_note(&project));

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	let place_log = fs::read_to_string(project.path("place.log")).unwrap();
	let is_worktree: Vec<bool> = place_log
		.lines()
		.map(|line| line == project.root().to_str().unwrap())
		.collect();
	assert_eq!(is_worktree, [true, false]);
}

#[test]
fn two_checks_are_not_blamed_for_the_same_saved_file() {
	let project = gated_project(
		"[check.a]\ncommand = [\"gated\"]\ninput = [\"*.txt\"]\n\n[check.b]\ncommand = [\"beside\"]\ninput = [\"*.txt\"]\n",
		"",
	);
	project.tool("beside", "echo run >>\"$top/beside.log\"");
	let captured = when_changed(&project, &FULL, 2, &saved_note(&project));

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
}

#[test]
fn edit_that_is_put_back_in_each_run_never_becomes_a_write_of_the_check() {
	for setting in [WHOLE, EACH] {
		let project = gated_project(setting, "! grep --quiet bad *.txt");
		let put_back = |_: usize| {
			project.write("a.txt", "other\n");
			project.write("a.txt", "a\n");
		};
		let captured = when_changed(&project, &FULL, 3, &put_back);
		assert_eq!(captured.code, Some(1_i32), "{setting} {captured:?}");
		assert!(
			project.masked(&captured).contains("a.txt keeps changing"),
			"{setting} {captured:?}"
		);

		project.write("a.txt", "bad\n");
		let hidden = when_changed(&project, &FULL, 1, &|_| {
			project.write("a.txt", "good\n");
			project.write("a.txt", "bad\n");
		});
		assert_eq!(hidden.code, Some(1_i32), "{setting} {hidden:?}");
		assert_eq!(project.line_count("gated.log"), 6, "{setting}");
	}
}

#[test]
fn forced_run_forgets_who_wrote_what() {
	let project = gated_project(WHOLE, "");
	drop(when_changed(&project, &FULL, 1, &saved_note(&project)));
	assert_eq!(project.line_count("gated.log"), 2);

	drop(project.check(&FORCE));
	assert_eq!(project.line_count("gated.log"), 3);
	project.write("a.txt", "b\n");
	drop(when_changed(&project, &FULL, 1, &saved_note(&project)));

	assert_eq!(project.line_count("gated.log"), 5);

	drop(when_changed(&project, &FORCE, 1, &saved_note(&project)));
	assert_eq!(project.line_count("gated.log"), 7);
}

#[test]
fn file_that_the_check_reads_and_somebody_changes_gives_no_stored_pass() {
	let project = gated_project(WHOLE, "cat notes.md >/dev/null");
	let captured = when_changed(&project, &FULL, 1, &saved_note(&project));

	assert_snapshot!("maybe_the_check", project.masked(&captured));
	assert_eq!(project.line_count("gated.log"), 2);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 3);
}

#[test]
fn without_a_tracer_a_saved_file_costs_no_second_run_and_nothing_is_stored() {
	let mut project = gated_project(WHOLE, "");
	without_tracer(&mut project);
	let captured = when_changed(&project, &FULL, 1, &saved_note(&project));

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert!(
		project
			.masked(&captured)
			.contains("maybe by the check: result not stored"),
		"{captured:?}"
	);
	assert_eq!(project.line_count("gated.log"), 1);
	assert_eq!(project.code(&FULL), 0_i32);
	assert_eq!(project.line_count("gated.log"), 2);
}

#[test]
fn each_file_is_judged_again_when_a_tracked_file_changed_beside_the_moved_one() {
	let project = gated_project(EACH, "echo \"$*\" >>\"$top/file.log\"");
	project.write("b.txt", "b\n");
	let captured = when_changed(&project, &FULL, 1, &|_| {
		project.write("b.txt", "edited\n");
		project.write("notes.md", "edited\n");
	});
	let file_log = fs::read_to_string(project.path("file.log")).unwrap();

	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert_eq!(
		file_log
			.lines()
			.filter(|line| line.contains("a.txt"))
			.count(),
		3,
		"{file_log}"
	);
}
