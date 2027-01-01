use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::main_entry::main_entry;

fn exit(argument_list: &[&str]) -> ExitCode {
	main_entry(argument_list.iter().map(OsString::from))
}

#[test]
fn a_wrong_command_line_or_folder_has_its_exit_code() {
	let folder = tempfile::tempdir().expect("no folder");
	let known = folder.path().display().to_string();
	let missing = PathBuf::from(&known).join("gone").display().to_string();
	for (argument_list, code) in [
		(["campaign", "--version"].as_slice(), 0),
		(&["campaign", "--odd"], 64),
		(&["campaign", "report"], 64),
		(&["campaign", "report", &known], 64),
		(&["campaign", "report", &missing], 74),
		(&["campaign", "repeat", &known, "3"], 64),
		(
			&["campaign", "run", &missing, "--check", "a", "--folder", "b"],
			74,
		),
	] {
		assert_eq!(
			exit(argument_list),
			ExitCode::from(code),
			"{argument_list:?}"
		);
	}
}
