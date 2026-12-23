use crate::answer::Answer;
use crate::argument::{Argument, ArgumentKind};
use crate::call::{Call, Outcome};

fn parsed(line: &str) -> Call<'_> {
	Call::parse(line.as_bytes()).unwrap()
}

fn argument_list(line: &str) -> Vec<(ArgumentKind, String)> {
	parsed(line)
		.argument_list
		.into_iter()
		.map(|Argument { kind, value }| (kind, String::from_utf8(value.into_owned()).unwrap()))
		.collect()
}

#[test]
fn missing_file_has_its_folder_its_name_and_its_error() {
	let line = r#"52372 newfstatat(AT_FDCWD</t/sample>, "missing.toml", 0x7ffc830dcb90, 0) = -1 ENOENT (No such file or directory)"#;
	let call = parsed(line);
	assert_eq!(call.process, 52_372);
	assert_eq!(call.name, b"newfstatat");
	assert_eq!(call.outcome, Outcome::Failed(Answer::Missing));
	assert_eq!(
		argument_list(line),
		[
			(ArgumentKind::WorkingFolder, "/t/sample".to_owned()),
			(ArgumentKind::Text, "missing.toml".to_owned()),
			(ArgumentKind::Other, "0x7ffc830dcb90".to_owned()),
			(ArgumentKind::Other, "0".to_owned()),
		]
	);
}

#[test]
fn escapes_are_undone_in_text_and_descriptor() {
	let call = parsed(
		r#"1 openat(AT_FDCWD</t>, "sub dir/\303\251\"q\\.txt", O_RDONLY) = 3</t/sub dir/\303\251\"q\\.txt>"#,
	);
	assert_eq!(
		call.argument_list[1].value.as_ref(),
		"sub dir/\u{e9}\"q\\.txt".as_bytes()
	);
	assert_eq!(
		call.real_path.as_ref(),
		"/t/sub dir/\u{e9}\"q\\.txt".as_bytes()
	);
	assert_eq!(call.number, 3);
	let control = parsed(r#"1 stat("\n\t\r\v\f\0012\1x\377", 0x1) = 0"#);
	assert_eq!(
		control.argument_list[0].value.as_ref(),
		b"\n\t\r\x0b\x0c\x012\x01x\xff"
	);
}

#[test]
fn angle_bracket_is_raw_in_text_and_octal_in_descriptor() {
	let call = parsed(
		r#"61455 openat(AT_FDCWD</t/gr>, "g/a<b>c", O_RDONLY|O_CLOEXEC) = 3</t/gr/g/a\74b\76c>"#,
	);
	assert_eq!(call.argument_list[1].value.as_ref(), b"g/a<b>c");
	assert_eq!(call.real_path.as_ref(), b"/t/gr/g/a<b>c");
}

#[test]
fn separators_inside_a_name_do_not_end_it() {
	let list = argument_list(r#"1 stat("a, b) = 3", {st_mode=S_IFREG|0644, st_size=1, ...}) = 0"#);
	assert_eq!(list[0], (ArgumentKind::Text, "a, b) = 3".to_owned()));
	assert_eq!(list.len(), 2);
}

#[test]
fn count_comment_and_wide_alignment_are_accepted() {
	let call =
		parsed("52384 getdents64(3</t/sub dir>, 0x646724817670 /* 3 entries */, 32768) = 80");
	assert_eq!(call.argument_list[0].kind, ArgumentKind::Descriptor);
	assert_eq!(call.argument_list[0].value.as_ref(), b"/t/sub dir");
	assert_eq!(
		parsed(r#"1 chdir("/t")                      = 0"#).outcome,
		Outcome::Done
	);
	assert_eq!(parsed("1 fork()              = 7").number, 7);
}

#[test]
fn struct_and_array_are_1_argument() {
	let list =
		argument_list(r#"1 execve("/bin/x", ["x", "a)b", "c,\"d"...], 0x7ffe /* 45 vars */) = 0"#);
	assert_eq!(list.len(), 3);
	assert_eq!(list[1].1, r#"["x", "a)b", "c,\"d"...]"#);
	let how = argument_list(
		"1 openat2(3</t>, \"x\", {flags=O_RDONLY|O_CLOEXEC, resolve=RESOLVE_BENEATH}, 24) = 4</t/x>",
	);
	assert_eq!(
		how[2].1,
		"{flags=O_RDONLY|O_CLOEXEC, resolve=RESOLVE_BENEATH}"
	);
	let nested = argument_list("1 clone3({flags=0, cgroup=3</a)b>}, 88) = 5");
	assert_eq!(nested[0].1, "{flags=0, cgroup=3</a)b>}");
}

#[test]
fn descriptor_without_a_usable_path_is_empty() {
	for descriptor in [
		"3<socket:[1562547]>",
		"3<pipe:[7]>",
		"3<anon_inode:[io_uring]>",
		"3</t/gone>(deleted)",
	] {
		let line = format!("1 fchdir({descriptor}) = 0");
		assert_eq!(
			argument_list(&line),
			[(ArgumentKind::Descriptor, String::new())]
		);
		let opened = format!("1 open(\"x\", O_RDONLY) = {descriptor}");
		assert!(parsed(&opened).real_path.is_empty(), "{descriptor}");
	}
}

#[test]
fn cut_text_is_known_as_cut() {
	let list =
		argument_list(r#"1 stat("yyy"..., 0x7ffed2b9e150) = -1 ENAMETOOLONG (File name too long)"#);
	assert_eq!(list[0], (ArgumentKind::CutText, "yyy".to_owned()));
}

#[test]
fn unknown_result_and_injected_error_are_read() {
	assert_eq!(
		parsed(r#"1 open("x", O_RDONLY) = ?"#).outcome,
		Outcome::Unknown
	);
	assert_eq!(
		parsed(r#"1 open("x", O_RDONLY) = ? ERESTARTSYS (To be restarted if SA_RESTART is set)"#)
			.outcome,
		Outcome::Unknown
	);
	assert_eq!(
		parsed("1 io_uring_setup(8, 0x7ff) = -1 ENOSYS (Function not implemented) (INJECTED)")
			.outcome,
		Outcome::Failed(Answer::Silent)
	);
}

#[test]
fn line_that_is_not_a_whole_call_is_nothing() {
	for line in [
		"",
		"open(\"x\") = 0",
		"410988 ???( <unfinished ...>",
		"410987 ???(",
		"1 +++ exited with 0 +++",
		"1 open(\"x\", O_RDONLY <unfinished ...>",
		"1 <... openat resumed>) = 3",
		"1 open(\"x",
		"1 open(\"x\", O_RDONLY)",
		"1 open(\"x\", O_RDONLY) = 3</t",
		"1 open(\"x\", O_RDONLY) = -1 ENOE",
		"1 open(\"x\", O_RDONLY) = nothing",
		"1 openat(AT_FDCWD</t",
		"1 open(\"x\\",
		"99999999999 open(\"x\", O_RDONLY) = 3",
	] {
		assert_eq!(Call::parse(line.as_bytes()), None, "{line}");
	}
}
