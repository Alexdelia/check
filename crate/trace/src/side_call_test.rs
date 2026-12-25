use crate::Access;
use crate::test_support::{access_list, failure};

fn answer(call: &str) -> Vec<Access> {
	access_list(&format!("1 {call}\n"))
		.into_iter()
		.map(|entry| entry.1)
		.collect()
}

#[test]
fn call_that_only_names_a_file_tells_if_it_is_there() {
	for call in [
		r#"chown("x", -1, 100)"#,
		r#"fchownat(AT_FDCWD</work>, "x", -1, 100, 0)"#,
		r#"getxattr("x", "user.a", 0x1, 100)"#,
		r#"lgetxattr("x", "user.a", 0x1, 100)"#,
		r#"llistxattr("x", 0x1, 152)"#,
		r#"name_to_handle_at(AT_FDCWD</work>, "x", {handle_bytes=0}, 0x1, 0)"#,
		r#"setxattr("x", "user.a", "1", 1, 0)"#,
		r#"statfs("x", 0x1)"#,
		r#"utimensat(AT_FDCWD</work>, "x", NULL, 0)"#,
		r#"utimes("x", NULL)"#,
	] {
		assert_eq!(answer(&format!("{call} = 0")), [Access::Stat], "{call}");
		assert_eq!(
			answer(&format!("{call} = -1 ENOENT (No such file or directory)")),
			[Access::Absent],
			"{call}"
		);
	}
	assert_eq!(
		answer(r#"getxattr("x", "user.a", 0x1, 100) = -1 ENODATA (No data available)"#),
		[Access::Stat]
	);
}

#[test]
fn time_set_through_a_descriptor_names_no_file() {
	assert_eq!(answer("utimensat(4</work/x>, NULL, NULL, 0) = 0"), []);
}

#[test]
fn other_view_of_the_disk_is_unusable() {
	for (call, name) in [
		("setns(3</proc/7/ns/mnt>, CLONE_NEWNS) = 0", "setns"),
		(r#"umount2("/mnt", 0) = 0"#, "umount2"),
	] {
		assert_eq!(
			failure(&format!("1 {call}\n")),
			format!("trace not usable: the program changed what a path means with {name}")
		);
	}
	assert_eq!(
		answer(r#"umount2("x", 0) = -1 EPERM (Operation not permitted)"#),
		[]
	);
}
