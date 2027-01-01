use std::fs;

use crate::checker::{AWAIT_EDIT, Bench};

#[test]
fn a_hook_that_throws_unstaged_edits_away_does_damage() {
	let bench = Bench::new(
		"[[ -z ${GIT_INDEX_FILE:-} ]] || git diff --name-only --diff-filter=M | while read -r file; do git checkout-index --force -- \"$file\"; done",
	);
	bench.blamed(43, 2, "damage: (part/");
}

#[test]
fn a_hook_that_stages_the_unstaged_edits_does_damage_and_is_undone() {
	let bench = Bench::new("[[ -z ${GIT_INDEX_FILE:-} ]] || git add --all");
	bench.blamed(43, 2, "git: index changed");
}

#[test]
fn an_edit_of_the_user_that_is_written_over_is_damage() {
	let bench = Bench::new(&format!(
		"{AWAIT_EDIT} ! edited || cp \"$work\"/old/* part/"
	));
	bench.blamed(79, 1, "damage: (part/");
}

#[test]
fn a_crash_beside_an_edit_is_no_answer() {
	let crash = "{ echo 'thread main panicked' >&2; exit 101; }";
	let bench = Bench::new(&format!("{AWAIT_EDIT} ! edited || {crash}"));
	bench.blamed(79, 1, "no answer: (no readable document");
}

#[test]
fn a_crash_after_a_signal_is_no_answer() {
	let bench = Bench::new(
		"trap 'echo \"thread main panicked\" >&2; exit 101' INT TERM; echo >>\"$HOME/.cache/turn\"; case $(wc -l <\"$HOME/.cache/turn\") in 1) sleep 0.6 ;; 2) for _ in {1..100}; do sleep 0.05; done ;; esac",
	);
	bench.blamed(188, 1, "no answer: (exit 101 after SIG");
}

#[test]
fn a_lock_left_in_the_git_folder_is_damage_and_stops_no_walk() {
	let bench = Bench::new(": >.git/index.lock");
	bench.blamed(14, 1, "damage: (git: .git/index.lock left behind");
}

#[test]
fn what_the_forced_run_does_to_a_file_is_damage() {
	let bench = Bench::new(
		"[[ $* != *--force* ]] || echo '# left' >>part/text.sh; status=passed passed=true",
	);
	bench.blamed(14, 1, "damage: (with --force: part/text.sh: content");
	let text = bench.path("work/check/repo/part/text.sh");
	let left = fs::read_to_string(text).unwrap_or_default();
	assert!(!left.contains("# left"), "{left}");
}

#[test]
fn a_report_that_crashes_after_a_commit_is_no_answer() {
	let bench = Bench::new(":");
	bench.changed(
		"check",
		"\tcat \"$last\"\n\texit 0",
		"\techo 'thread main panicked' >&2\n\texit 101",
	);
	bench.blamed(
		43,
		2,
		"no answer: (no readable document of `check report`, exit 101",
	);
}
