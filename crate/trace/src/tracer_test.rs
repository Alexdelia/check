use std::path::Path;

use crate::tracer_argument_list;

fn argument_list(output: &str) -> Vec<String> {
	tracer_argument_list(Path::new(output))
		.into_iter()
		.map(|argument| argument.into_string().unwrap())
		.collect()
}

#[test]
fn output_file_and_the_end_of_options_come_last() {
	let list = argument_list("/run/a.strace");
	assert_eq!(list[list.len() - 3..], ["-o", "/run/a.strace", "--"]);
}

#[test]
fn output_name_never_starts_a_command() {
	assert!(argument_list("|run").contains(&"./|run".to_owned()));
}

#[test]
fn paths_are_whole_and_calls_are_printed_when_they_end() {
	let list = argument_list("/a");
	for expected in [["-s", "4096"], ["-e", "status=!detached"], ["-I", "2"]] {
		assert!(list.windows(2).any(|pair| pair == expected), "{expected:?}");
	}
	for flag in [
		"-f",
		"--seccomp-bpf",
		"-q",
		"-y",
		"--decode-pids=pidns",
		"--signal=!SIGCHLD,SIGCONT,SIGURG,SIGWINCH",
		"inject=io_uring_setup:error=ENOSYS",
	] {
		assert!(list.contains(&flag.to_owned()), "{flag}");
	}
}

#[test]
fn every_syscall_the_reader_needs_is_asked_for() {
	let list = tracer_argument_list(Path::new("/a"));
	let set = list
		.iter()
		.find_map(|argument| argument.to_str()?.strip_prefix("trace="))
		.unwrap();
	let name_list: Vec<&str> = set.split(',').collect();
	for name in [
		"?open",
		"?openat2",
		"?execve",
		"?statx",
		"?getdents64",
		"?fchdir",
		"?clone3",
		"?vfork",
		"?renameat2",
		"?unlinkat",
		"?connect",
		"?bind",
		"?io_uring_setup",
		"?rseq",
		"?pivot_root",
		"?readlink",
		"?readlinkat",
		"?fchmodat",
		"?sendto",
		"?stat64",
		"?statfs",
		"?utimensat",
		"?setns",
	] {
		assert!(name_list.contains(&name), "{name}");
	}
}
