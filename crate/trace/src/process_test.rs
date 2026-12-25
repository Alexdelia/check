use crate::Access;
use crate::test_support::{access_list, failure};

fn path_list(line_list: &[&str]) -> Vec<String> {
	access_list(&format!("{text}\n", text = line_list.join("\n")))
		.into_iter()
		.map(|(path, access)| {
			assert_ne!(access, Access::Absent);
			path
		})
		.collect()
}

#[test]
fn first_process_starts_in_the_given_folder() {
	assert_eq!(path_list(&["7 stat(\"a\", {}) = 0"]), ["/work/a"]);
}

#[test]
fn folder_follows_chdir_and_fchdir() {
	let line_list = [
		"1 chdir(\"/elsewhere\") = 0",
		"1 chdir(\"sub\") = 0",
		"1 stat(\"a\", {}) = 0",
		"1 fchdir(3</work/b>) = 0",
		"1 stat(\"c\", {}) = 0",
		"1 chdir(\"/no\") = -1 EACCES (Permission denied)",
		"1 stat(\"d\", {}) = 0",
	];
	assert_eq!(
		path_list(&line_list),
		[
			"/elsewhere",
			"/elsewhere/sub",
			"/elsewhere/sub/a",
			"/no",
			"/work/b",
			"/work/b/c",
			"/work/b/d"
		]
	);
}

#[test]
fn printed_folder_wins_over_the_followed_one() {
	let line_list = [
		"1 openat(AT_FDCWD</work/real>, \"a\", O_RDONLY) = 3</work/real/a>",
		"1 stat(\"b\", {}) = 0",
	];
	assert_eq!(path_list(&line_list), ["/work/real/a", "/work/real/b"]);
}

#[test]
fn child_starts_where_its_parent_is_and_moves_alone() {
	let line_list = [
		"1 clone(child_stack=NULL, flags=CLONE_CHILD_CLEARTID|SIGCHLD, child_tidptr=0x717e0d042a10) = 2",
		"2 chdir(\"/child\") = 0",
		"2 stat(\"a\", {}) = 0",
		"1 stat(\"b\", {}) = 0",
	];
	assert_eq!(path_list(&line_list), ["/child", "/child/a", "/work/b"]);
}

#[test]
fn threads_share_1_folder() {
	let line_list = [
		"2 stat(\"early\", {}) = 0",
		"1 clone3({flags=CLONE_VM|CLONE_FS|CLONE_THREAD, exit_signal=0}, 88) = 2",
		"1 clone3({flags=CLONE_VM|CLONE_FS|CLONE_THREAD, exit_signal=0}, 88) = 3",
		"2 chdir(\"/moved\") = 0",
		"1 stat(\"a\", {}) = 0",
		"3 stat(\"b\", {}) = 0",
	];
	let first = "1 stat(\"start\", {}) = 0";
	let whole = [[first].as_slice(), &line_list].concat();
	assert_eq!(
		path_list(&whole),
		[
			"/moved",
			"/moved/a",
			"/moved/b",
			"/work/early",
			"/work/start"
		]
	);
}

#[test]
fn child_seen_before_its_parent_says_so_waits_for_its_folder() {
	let line_list = [
		"1 chdir(\"/parent\") = 0",
		"2 execve(\"./run\", [\"run\"], 0x1) = 0",
		"2 chdir(\"sub\") = 0",
		"2 stat(\"a\", {}) = 0",
		"3 stat(\"grandchild\", {}) = 0",
		"2 vfork() = 3",
		"1 vfork() = 2",
	];
	assert_eq!(
		path_list(&line_list),
		[
			"/parent",
			"/parent/run",
			"/parent/sub",
			"/parent/sub/a",
			"/parent/sub/grandchild"
		]
	);
}

#[test]
fn waiting_child_learns_its_folder_from_its_own_call() {
	let line_list = [
		"1 stat(\"/first\", {}) = 0",
		"2 stat(\"a\", {}) = 0",
		"2 openat(AT_FDCWD</other>, \"b\", O_RDONLY) = 3</other/b>",
	];
	assert_eq!(path_list(&line_list), ["/first", "/other/a", "/other/b"]);
}

#[test]
fn moved_child_waits_for_its_parent_even_when_its_folder_is_printed() {
	let line_list = [
		"1 chdir(\"/parent\") = 0",
		"2 stat(\"a\", {}) = 0",
		"2 chdir(\"link\") = 0",
		"2 openat(AT_FDCWD</real>, \"b\", O_RDONLY) = 3</real/b>",
		"1 vfork() = 2",
	];
	assert_eq!(
		path_list(&line_list),
		["/parent", "/parent/a", "/parent/link", "/real/b"]
	);
}

#[test]
fn waiting_change_keeps_its_place_in_time() {
	let line_list = [
		"1 stat(\"/first\", {}) = 0",
		"2 open(\"out\", O_WRONLY|O_CREAT, 0666) = 3</work/out>",
		"2 rename(\"out\", \"final\") = 0",
		"1 stat(\"final\", {}) = 0",
		"1 vfork() = 2",
	];
	assert_eq!(path_list(&line_list), ["/first"]);
}

#[test]
fn number_used_again_is_a_new_process() {
	let line_list = [
		"1 fork() = 2",
		"2 chdir(\"/old\") = 0",
		"1 fork() = 2",
		"2 stat(\"a\", {}) = 0",
	];
	assert_eq!(path_list(&line_list), ["/old", "/work/a"]);
}

#[test]
fn process_whose_folder_stays_unknown_makes_the_trace_unusable() {
	assert_eq!(
		failure("1 stat(\"/a\", {}) = 0\n9 stat(\"secret\", {}) = 0\n"),
		"trace not usable: the folder of a process is unknown, it used secret"
	);
}

#[test]
fn process_of_an_inner_number_space_is_known_by_its_outer_number() {
	let line_list = [
		"1 chdir(\"/parent\") = 0",
		"1 fork() = 2 /* 702 in strace's PID NS */",
		"702 stat(\"a\", {}) = 0",
	];
	assert_eq!(path_list(&line_list), ["/parent", "/parent/a"]);
}
