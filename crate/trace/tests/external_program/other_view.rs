use trace::{Access, Changed, Trace, Unseen};

use crate::project::Project;
use crate::rare_way::project;

fn trace_of(script: &str) -> Option<(Project, Trace)> {
	let project = Project::with_supervisor();
	project.write("folder/input", "good\n");
	let captured = project.watched(&["-c", script]);
	let report = project.report();
	if !captured.passed() {
		return None;
	}
	report.trace.unwrap();
	let trace = project.watched_trace();
	Some((project, trace))
}

fn is_supported() -> bool {
	Project::with_supervisor().passes("unshare -Urm true")
}

#[test]
fn own_user_and_mount_namespace_is_followed_while_nothing_is_mounted() {
	if is_supported() {
		let (project, trace) = trace_of("unshare -Urm cat folder/input").unwrap();
		assert_eq!(trace.unseen_list, []);
		let access = trace.access_map.get(&project.path("folder/input"));
		assert_eq!(access, Some(&Access::Read));
	}
}

#[test]
fn view_that_a_program_changed_is_told_and_never_guessed() {
	if !is_supported() {
		return;
	}
	for script in [
		"unshare -Urm bash -c 'mount -t tmpfs none folder; test ! -e folder/input'",
		"unshare -Urm bash -c 'mount --bind folder ignored; cat ignored/input'",
		"unshare -Ur chroot / cat \"$PWD/folder/input\"",
	] {
		let full = format!("mkdir ignored; {script}");
		let (_, trace) = trace_of(&full).unwrap_or_else(|| panic!("{script}"));
		assert!(
			matches!(trace.unseen_list.as_slice(), [Unseen::NotFollowed(_)]),
			"{script} {list:?}",
			list = trace.unseen_list
		);
	}
}

#[test]
fn what_the_tracer_changes_after_a_mount_is_told() {
	if !is_supported() {
		return;
	}
	let (project, program) = project();
	for (script, expected) in [
		("exec $0 occupied", Changed::Listener),
		("exec $0 'strict by seccomp'", Changed::Strict),
	] {
		let mounted = format!("mount -t tmpfs none home; {script}");
		let word_list = ["unshare", "-Urm", "bash", "-c", &mounted];
		let line = format!("exec {word_list} \"$0\"", word_list = quoted(&word_list));
		let shell = project.shell().to_path_buf();
		let captured = project.watched_program(&shell, &["-c", &line, program.to_str().unwrap()]);
		assert!(!captured.passed(), "{script}");
		let changed_list = project.report().changed_list;
		assert!(
			changed_list.contains(&expected),
			"{script} {changed_list:?}"
		);
	}
}

fn quoted(word_list: &[&str]) -> String {
	word_list
		.iter()
		.map(|word| format!("'{word}'", word = word.replace('\'', "'\\''")))
		.collect::<Vec<_>>()
		.join(" ")
}
