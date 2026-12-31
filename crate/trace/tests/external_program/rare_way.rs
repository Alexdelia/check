use std::path::PathBuf;

use trace::{Access, Changed, Reason, Trace, Unseen};

use crate::program::{example, program_on_path};
use crate::project::Project;

const COMPILE: &str =
	"mkdir -p folder full/inside real && cc -pthread -o ignored/way ignored/way.c && cp input real";
const DELAY_LIST: [&str; 8] = [
	"0", "2000", "5000", "10000", "20000", "30000", "50000", "80000",
];
const NOT_SUPPORTED: i32 = 9;
const ROUND_COUNT: usize = 4;
const SAW_IT: i32 = 0;
const SAW_NOTHING: i32 = 7;
const SOURCE: &str = include_str!("../fixture/rare_way.c");

pub(crate) fn project() -> (Project, PathBuf) {
	let project = Project::with_supervisor();
	project.write("ignored/way.c", SOURCE);
	project.write("input", "good\n");
	assert!(project.passes(COMPILE));
	let program = project.path("ignored/way");
	(project, program)
}

fn is_told(trace: &Trace) -> bool {
	matches!(trace.unseen_list.as_slice(), [Unseen::NotFollowed(_), ..])
}

#[test]
fn strict_mode_that_the_tracer_forbids_is_told() {
	let (project, program) = project();
	for way in ["strict by prctl", "strict by seccomp"] {
		assert!(!project.watched_program(&program, &[way]).passed(), "{way}");
		assert_eq!(project.report().changed_list, [Changed::Strict], "{way}");
	}
}

#[test]
fn process_whose_memory_is_closed_is_told() {
	let (project, program) = project();
	assert!(
		project
			.watched_program(&program, &["not dumpable"])
			.passed()
	);
	let trace = project.report().trace.unwrap();
	let access = trace.access_map.get(&project.path("input"));
	assert!(is_told(&trace) || access == Some(&Access::Read));
}

#[test]
fn call_with_a_foreign_number_is_told() {
	if cfg!(target_arch = "x86_64") {
		let (project, program) = project();
		assert!(
			project
				.watched_program(&program, &["foreign number"])
				.passed()
		);
		assert!(is_told(&project.report().trace.unwrap()));
	}
}

#[test]
fn mount_without_the_right_to_it_changes_nothing() {
	let (project, program) = project();
	let captured = project.watched_program(&program, &["mounted without rights"]);
	let trace = project.report().trace.unwrap();
	if captured.passed() {
		assert_eq!(trace.unseen_list, []);
		let access = trace.access_map.get(&project.path("input"));
		assert_eq!(access, Some(&Access::Read));
	}
}

#[test]
fn file_system_served_by_the_command_never_holds_the_watcher() {
	let (project, program) = project();
	let script = format!(
		"unshare -Urm {watch} {program} 'own file system'",
		watch = example("watch").display(),
		program = program.display()
	);
	let captured = project.run_shell(&["-c", &format!("{script}; echo $?")]);
	assert!(
		captured.passed(),
		"{NOT_SUPPORTED} is no fuse here: {captured:?}"
	);
}

#[test]
fn file_behind_a_link_of_another_thread_is_seen_or_told() {
	let (project, program) = project();
	for delay in DELAY_LIST
		.iter()
		.cycle()
		.take(DELAY_LIST.len() * ROUND_COUNT)
	{
		let captured = project.watched_program(&program, &["linked by another thread", delay]);
		let trace = project.report().trace.unwrap();
		assert!(matches!(captured.code, Some(SAW_IT | SAW_NOTHING)));
		let access = trace.access_map.get(&project.path("real/input"));
		assert!(
			!captured.passed() || is_told(&trace) || access == Some(&Access::Read),
			"{delay}: {trace:?}"
		);
	}
}

#[test]
fn command_that_could_not_be_watched_tells_what_it_lost() {
	let (project, program) = project();
	if !project.passes("unshare -Ur true") {
		return;
	}
	let occupied = program.into_os_string();
	let outer_list = ["unshare".into(), "-Ur".into(), occupied, "occupied".into()];
	let captured = project.watched_under(&outer_list, &program_on_path("cat"), &["input"]);
	assert!(captured.passed(), "{captured:?}");
	let report = project.report();
	assert_eq!(report.trace, Err(Reason::AlreadyTraced));
	assert_eq!(report.changed_list, [Changed::AnyPrivilege]);
}

#[test]
fn text_that_only_the_kernel_can_read_is_told() {
	for way in ["secret path", "secret flags"] {
		let (project, program) = project();
		let captured = project.watched_program(&program, &[way]);
		if captured.code != Some(NOT_SUPPORTED) {
			assert!(captured.passed(), "{way}: {captured:?}");
			assert!(is_told(&project.report().trace.unwrap()), "{way}");
		}
	}
}

#[test]
fn child_that_makes_what_its_parent_missed_is_never_held() {
	let (project, program) = project();
	for way in ["spawned with an open", "moved by a vfork child"] {
		let captured = project.watched_program(&program, &[way]);
		assert!(captured.passed(), "{way}: {captured:?}");
		assert_eq!(project.report().trace.unwrap().unseen_list, [], "{way}");
	}
}
