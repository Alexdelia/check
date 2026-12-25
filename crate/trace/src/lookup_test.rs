use crate::Access;
use crate::test_support::{access_list, read, written_list};

fn answer(call: &str) -> Option<Access> {
	let known = access_list(&format!("1 {call}\n"));
	assert!(known.len() < 2, "{call}: {known:?}");
	known.into_iter().next().map(|(path, access)| {
		assert_eq!(path, "/work/x", "{call}");
		access
	})
}

#[test]
fn stat_family_looks_at_what_is_there() {
	for call in [
		r#"stat("x", {st_mode=S_IFREG|0644, ...}) = 0"#,
		r#"lstat("x", {st_mode=S_IFREG|0644, ...}) = 0"#,
		r#"newfstatat(AT_FDCWD</work>, "x", {st_mode=S_IFREG|0644, ...}, 0) = 0"#,
		r#"statx(AT_FDCWD</work>, "x", AT_STATX_SYNC_AS_STAT, STATX_ALL, {stx_mask=1}) = 0"#,
		r#"access("x", R_OK) = 0"#,
		r#"access("x", W_OK) = -1 EACCES (Permission denied)"#,
		r#"faccessat(AT_FDCWD</work>, "x", X_OK) = 0"#,
		r#"faccessat2(AT_FDCWD</work>, "x", X_OK, AT_EACCESS) = 0"#,
		r#"readlink("x", "/target", 4096) = 7"#,
		r#"stat("x", 0x1) = -1 ELOOP (Too many levels of symbolic links)"#,
		r#"chdir("x") = 0"#,
	] {
		assert_eq!(answer(call), Some(Access::Stat), "{call}");
	}
}

#[test]
fn every_lookup_of_nothing_is_absent() {
	for call in [
		r#"open("x", O_RDONLY) = -1 ENOENT (No such file or directory)"#,
		r#"openat(AT_FDCWD</work>, "x", O_RDONLY|O_CREAT) = -1 ENOENT (No such file or directory)"#,
		r#"openat(AT_FDCWD</work>, "x", O_RDONLY) = -1 ENOTDIR (Not a directory)"#,
		r#"stat("x", 0x1) = -1 ENOENT (No such file or directory)"#,
		r#"access("x", F_OK) = -1 ENOTDIR (Not a directory)"#,
		r#"execve("x", ["x"], 0x1 /* 1 var */) = -1 ENOENT (No such file or directory)"#,
		r#"chdir("x") = -1 ENOENT (No such file or directory)"#,
		r#"unlink("x") = -1 ENOENT (No such file or directory)"#,
		r#"truncate("x", 0) = -1 ENOENT (No such file or directory)"#,
		r#"mkdir("x", 0777) = -1 ENOENT (No such file or directory)"#,
	] {
		assert_eq!(answer(call), Some(Access::Absent), "{call}");
	}
}

#[test]
fn file_that_is_no_folder_is_not_absent() {
	for call in [
		r#"openat(AT_FDCWD</work>, "x", O_RDONLY|O_DIRECTORY) = -1 ENOTDIR (Not a directory)"#,
		r#"stat("x/", 0x1) = -1 ENOTDIR (Not a directory)"#,
		r#"chdir("x") = -1 ENOTDIR (Not a directory)"#,
		r#"rmdir("x") = -1 ENOTDIR (Not a directory)"#,
	] {
		assert_eq!(answer(call), Some(Access::Stat), "{call}");
	}
}

#[test]
fn call_that_says_nothing_about_the_path_is_left_out() {
	for error in [
		"EAGAIN",
		"EBADF",
		"EFAULT",
		"EINTR",
		"EINVAL",
		"EMFILE",
		"ENAMETOOLONG",
		"ENFILE",
		"ENOMEM",
		"ENOSYS",
	] {
		for name in ["open", "stat", "execve", "mkdir"] {
			let call = format!("{name}(\"x\", 0) = -1 {error} (text)");
			assert_eq!(answer(&call), None, "{call}");
		}
	}
	assert_eq!(answer(r#"stat("x", 0x1) = ?"#), None);
	assert_eq!(answer(r#"open("x", O_RDONLY) = ?"#), None);
	assert_eq!(
		answer(r#"statx(3</work/x>, "", AT_EMPTY_PATH, STATX_ALL, {}) = 0"#),
		None
	);
	assert_eq!(
		answer(r#"openat(3</work>(deleted), "x", O_RDONLY) = -1 ENOENT (gone)"#),
		None
	);
}

#[test]
fn open_flag_decides_between_look_read_and_write() {
	let opened = |flag: &str| {
		let text = format!("1 openat(AT_FDCWD</work>, \"x\", {flag}) = 3</work/x>\n");
		(
			answer(text.trim_start_matches("1 ").trim_end()),
			written_list(&text).len(),
		)
	};
	assert_eq!(opened("O_RDONLY|O_CLOEXEC"), (Some(Access::Read), 0));
	assert_eq!(opened("O_RDONLY|O_CREAT, 0666"), (Some(Access::Read), 0));
	assert_eq!(opened("O_RDONLY|O_PATH"), (Some(Access::Stat), 0));
	assert_eq!(opened("O_RDONLY|O_DIRECTORY"), (Some(Access::Stat), 0));
	assert_eq!(opened("O_RDWR|O_TMPFILE, 0600"), (Some(Access::Stat), 0));
	assert_eq!(opened("O_RDWR"), (Some(Access::Read), 1));
	assert_eq!(opened("O_WRONLY|O_CREAT|O_TRUNC, 0666"), (None, 1));
	assert_eq!(opened("O_WRONLY|O_CREAT|O_APPEND, 0666"), (None, 1));
	assert_eq!(
		opened("O_RDWR|O_CREAT|O_EXCL, 0600"),
		(Some(Access::Absent), 1)
	);
	assert_eq!(opened("O_RDWR|O_TRUNC"), (None, 1));
	assert_eq!(
		opened("{flags=O_RDONLY, resolve=RESOLVE_BENEATH}, 24"),
		(Some(Access::Read), 0)
	);
	assert_eq!(
		written_list("1 creat(\"x\", 0644) = 3</work/x>\n"),
		["/work/x"]
	);
}

#[test]
fn file_that_is_no_link_was_there() {
	for call in [
		r#"readlink("x", 0x1, 4096) = -1 EINVAL (Invalid argument)"#,
		r#"readlinkat(AT_FDCWD</work>, "x", 0x1, 4096) = -1 EINVAL (Invalid argument)"#,
	] {
		assert_eq!(answer(call), Some(Access::Stat), "{call}");
	}
	assert_eq!(
		answer(r#"readlink("x", 0x1, 4096) = -1 ENOENT (No such file or directory)"#),
		Some(Access::Absent)
	);
}

#[test]
fn call_of_a_32_bit_program_is_a_look() {
	for name in ["stat64", "lstat64"] {
		assert_eq!(
			answer(&format!("{name}(\"x\", {{}}) = 0")),
			Some(Access::Stat)
		);
	}
	assert_eq!(
		answer("fstatat64(AT_FDCWD</work>, \"x\", {}, 0) = 0"),
		Some(Access::Stat)
	);
}

#[test]
fn refused_open_is_a_look() {
	assert_eq!(
		answer(r#"open("x", O_RDONLY) = -1 EACCES (Permission denied)"#),
		Some(Access::Stat)
	);
	assert_eq!(
		answer(r#"open("x", O_RDWR|O_CREAT|O_EXCL, 0600) = -1 EEXIST (File exists)"#),
		Some(Access::Stat)
	);
}

#[test]
fn refused_creation_looks_at_the_folder() {
	let refused = |name: &str| access_list(&format!("1 {name} = -1 EACCES (Permission denied)\n"));
	assert_eq!(
		refused(r#"mkdir("/nope", 0777)"#),
		[("/".to_owned(), Access::Stat)]
	);
	assert_eq!(
		refused(r#"mkdir("a/nope", 0777)"#),
		[("/work/a".to_owned(), Access::Stat)]
	);
	assert_eq!(
		refused(r#"open("nope", O_WRONLY|O_CREAT, 0666)"#),
		[("/work".to_owned(), Access::Stat)]
	);
}

#[test]
fn program_is_read_even_when_it_does_not_start_or_its_call_never_ends() {
	for result in [
		"0",
		"?",
		"-1 EACCES (Permission denied)",
		"-1 ENOEXEC (Exec format error)",
	] {
		assert_eq!(
			answer(&format!(
				"execve(\"x\", [\"x\"], 0x1 /* 1 var */) = {result}"
			)),
			Some(Access::Read)
		);
	}
	assert_eq!(
		answer(r#"execveat(4</work/x>, "", ["x"], 0x1, AT_EMPTY_PATH) = 0"#),
		Some(Access::Read)
	);
}

#[test]
fn listed_folder_is_known_under_every_name() {
	let text = concat!(
		"1 openat(AT_FDCWD</work>, \"link/sub\", O_RDONLY|O_DIRECTORY) = 3</work/real/sub>\n",
		"1 getdents64(3</work/real/sub>, 0x1 /* 3 entries */, 32768) = 80\n",
	);
	assert_eq!(
		access_list(text),
		[
			("/work/link/sub".to_owned(), Access::List),
			("/work/real/sub".to_owned(), Access::List),
		]
	);
	let gone = "1 getdents64(3</work/x>, 0x1, 32768) = -1 ENOENT (No such file or directory)\n";
	assert_eq!(access_list(gone), []);
}

#[test]
fn opened_link_is_known_under_both_names() {
	assert_eq!(
		access_list("52392 openat(AT_FDCWD</work>, \"link\", O_RDONLY) = 3</work/probe.sh>\n"),
		[
			("/work/link".to_owned(), Access::Read),
			("/work/probe.sh".to_owned(), Access::Read),
		]
	);
}

#[test]
fn root_of_a_resolution_is_the_descriptor() {
	assert_eq!(
		access_list(
			"1 openat2(4</work>, \"/x\", {flags=O_PATH, resolve=RESOLVE_IN_ROOT}, 24) = 5</work/x>\n"
		),
		[("/work/x".to_owned(), Access::Stat)]
	);
}

#[test]
fn name_is_kept_as_given_but_for_empty_steps() {
	let looked = |name: &str| {
		access_list(&format!("1 stat(\"{name}\", {{}}) = 0\n"))
			.remove(0)
			.0
	};
	assert_eq!(looked("."), "/work");
	assert_eq!(looked("./a//b/./c/"), "/work/a/b/c");
	assert_eq!(looked("link/../b"), "/work/link/../b");
	assert_eq!(looked("/"), "/");
	assert_eq!(looked("a/.hidden"), "/work/a/.hidden");
}

#[test]
fn immutable_and_kernel_files_are_never_recorded() {
	let text = concat!(
		"1 openat(AT_FDCWD</work>, \"/nix/store/hash-glibc/lib/libc.so.6\", O_RDONLY) = 3</nix/store/hash-glibc/lib/libc.so.6>\n",
		"1 open(\"/etc/ld.so.cache\", O_RDONLY) = 3</etc/ld.so.cache>\n",
		"1 access(\"/etc/ld-nix.so.preload\", R_OK) = -1 ENOENT (No such file or directory)\n",
		"1 open(\"/proc/self/maps\", O_RDONLY) = 3</proc/7/maps>\n",
		"1 open(\"/dev/null\", O_WRONLY|O_CREAT|O_TRUNC, 0666) = 3</dev/null>\n",
		"1 stat(\"/sys\", {}) = 0\n",
		"1 stat(\"/nix/store/a/../b\", {}) = 0\n",
	);
	let trace = read(text);
	assert_eq!(trace.access_map.len(), 0);
	assert_eq!(trace.written_set.len(), 0);
}

#[test]
fn file_reached_through_a_place_that_is_never_recorded_is_recorded() {
	let text = concat!(
		"1 openat(AT_FDCWD</work>, \"/proc/self/fd/9\", O_RDONLY) = 3</work/a>\n",
		"1 openat(AT_FDCWD</work>, \"/nix/store/hash-home/config\", O_RDONLY) = 3</work/b>\n",
		"1 stat(\"/nix/store/a/../../../work/c\", {}) = 0\n",
		"1 stat(\"/devoted\", {}) = 0\n",
	);
	let path_list: Vec<String> = access_list(text).into_iter().map(|entry| entry.0).collect();
	assert_eq!(
		path_list,
		[
			"/devoted",
			"/nix/store/a/../../../work/c",
			"/work/a",
			"/work/b"
		]
	);
}
