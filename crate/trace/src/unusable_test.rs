use std::fs::File;
use std::io::{BufReader, ErrorKind};
use std::path::Path;

use crate::Trace;
use crate::test_support::{access_list, failure};

#[test]
fn cut_path_makes_the_trace_unusable_and_is_named() {
	assert_eq!(
		failure("1 open(\"/long/name\"..., O_RDONLY) = 3</long/name>\n"),
		"trace not usable: a path is cut: /long/name"
	);
	let long = format!(
		"1 open(\"/{name}\"..., O_RDONLY) = 3\n",
		name = "y".repeat(4095)
	);
	assert!(failure(&long).len() < 300);
}

#[test]
fn cut_text_of_a_name_too_long_to_exist_is_nothing() {
	let text = "1 stat(\"/yyy\"..., 0x1) = -1 ENAMETOOLONG (File name too long)\n";
	assert_eq!(access_list(text), []);
}

#[test]
fn cut_program_argument_is_no_path() {
	let text = "1 execve(\"/bin/x\", [\"x\", \"long\"...], 0x1) = 0\n";
	assert_eq!(access_list(text).len(), 1);
}

#[test]
fn trace_without_an_end_is_unusable() {
	assert_eq!(
		failure("1 stat(\"/a\", {}) = 0\n1 open(\"/b"),
		"trace not usable: the last line is cut: 1 open(\"/b"
	);
}

#[test]
fn trace_that_misses_the_end_of_a_process_is_unusable() {
	let stopped = |text: &str, process: u32| {
		assert_eq!(
			failure(text),
			format!("trace not usable: the tracer stopped before the end of process {process}"),
			"{text}"
		);
	};
	stopped("1 stat(\"/a\", {}) = 0\n", 1);
	stopped(
		"1 fork() = 2\n2 stat(\"/a\", {}) = 0\n1 +++ exited with 0 +++\n",
		2,
	);
	stopped("1 fork() = 2\n1 +++ exited with 0 +++\n", 2);
	stopped("1 stat(\"/a\", {}) = 0\n410987 ???( <unfinished ...>\n", 1);
}

#[test]
fn file_reached_through_a_process_is_unusable() {
	for path in [
		"/proc/self/cwd/a",
		"/proc/7/root/etc/a",
		"/proc/thread-self/fd/3/a",
	] {
		assert_eq!(
			failure(&format!("1 stat(\"{path}\", {{}}) = 0\n")),
			format!("trace not usable: a file was reached through {path}")
		);
	}
	for path in [
		"/proc/self/cwd",
		"/proc/self/fd/3",
		"/proc/7/stat",
		"/proc/cpuinfo",
		"/proc",
	] {
		assert_eq!(
			access_list(&format!("1 stat(\"{path}\", {{}}) = 0\n")),
			[],
			"{path}"
		);
	}
}

#[test]
fn process_that_left_the_tracer_is_unusable() {
	assert_eq!(
		failure("1 clone(child_stack=NULL, flags=CLONE_UNTRACED|SIGCHLD) = 2\n"),
		"trace not usable: a process left the tracer with clone"
	);
}

#[test]
fn trace_without_a_call_is_unusable() {
	for text in ["", "nothing\n", "1 +++ exited with 0 +++\n"] {
		assert_eq!(
			failure(text),
			"trace not usable: no call was recorded, is tracing allowed here?"
		);
	}
}

#[test]
fn program_started_by_a_thread_is_not_named() {
	let text = concat!(
		"1 stat(\"/a\", {}) = 0\n",
		"1523425 +++ superseded by execve in pid 1523444 +++\n",
		"1523425 <... execve resumed>)           = -1 ENOSYS (Function not implemented)\n",
	);
	assert_eq!(
		failure(text),
		"trace not usable: a thread replaced its process by a program that is not named"
	);
}

#[test]
fn other_root_or_mount_changes_what_a_path_means() {
	for call in [
		"chroot(\"/new\")",
		"pivot_root(\"/tmp\", \"oldroot\")",
		"mount(\"newroot\", \"newroot\", NULL, MS_MGC_VAL|MS_BIND|MS_REC|MS_SLAVE, NULL)",
		"mount(\"tmpfs\", \"/tmp\", \"tmpfs\", MS_NOSUID|MS_NODEV, NULL)",
		"move_mount(5</a>, \"\", AT_FDCWD</b>, \"c\", MOVE_MOUNT_F_EMPTY_PATH)",
	] {
		let name = call.split('(').next().unwrap();
		assert_eq!(
			failure(&format!("1 {call} = 0\n")),
			format!("trace not usable: the program changed what a path means with {name}")
		);
		let refused = format!("1 {call} = -1 EPERM (Operation not permitted)\n");
		assert_eq!(access_list(&refused), [], "{call}");
	}
	let private = "1 mount(\"none\", \"/\", NULL, MS_REC|MS_PRIVATE, NULL) = 0\n";
	assert_eq!(access_list(private), []);
}

#[test]
fn line_nobody_understands_is_skipped() {
	let text = concat!(
		"strace: some remark\n",
		"\n",
		"410988 ???( <unfinished ...>\n",
		"1 future_call(\"/never\") = 0\n",
		"1 stat(\"/a\", {}) = 0\n",
		"1 rseq({cpu_id_start=0, flags=0}, 32, 0, 0x53053053) = 0\n",
	);
	assert_eq!(access_list(text).len(), 1);
}

#[test]
fn error_kind_is_invalid_data() {
	let error = Trace::read(b"".as_slice(), Path::new("/")).unwrap_err();
	assert_eq!(error.kind(), ErrorKind::InvalidData);
}

#[test]
fn trace_that_cannot_be_read_is_an_error() {
	let folder = BufReader::new(File::open("/").unwrap());
	let error = Trace::read(folder, Path::new("/")).unwrap_err();
	assert_eq!(error.kind(), ErrorKind::IsADirectory);
}
