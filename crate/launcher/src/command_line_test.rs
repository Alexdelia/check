use std::ffi::OsString;
use std::iter;

use crate::command_line::{LAUNCHER, launcher_argument_list};

fn entered(argument_list: Vec<OsString>) -> Option<String> {
	let whole: Vec<OsString> = iter::once(OsString::from("check"))
		.chain(argument_list)
		.collect();
	LAUNCHER.enter(&whole).map(|launch| format!("{launch:?}"))
}

#[test]
fn launcher_reads_the_words_and_the_command_back() {
	let word_list = ["/a folder\n", "7"].map(OsString::from);
	let mut argument_list = launcher_argument_list(&word_list);
	argument_list.extend(["cat", "--word", "--"].map(OsString::from));
	let told = entered(argument_list).unwrap();
	for part in [
		r#"argv: ["cat", "--word", "--"]"#,
		r#"word_list: ["/a folder\n", "7"]"#,
	] {
		assert!(told.contains(part), "{told}");
	}
}

#[test]
fn other_commands_are_left_to_somebody_else() {
	assert_eq!(entered(vec![OsString::from("run")]), None);
	assert_eq!(entered(Vec::new()), None);
}
