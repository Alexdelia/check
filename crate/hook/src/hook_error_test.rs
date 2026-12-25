use std::path::Path;

use crate::HookError;

#[test]
fn message_names_path_and_cause_on_one_line() {
	let error = HookError::at(Path::new("/one\ntwo"), "refused\n");
	assert_eq!(error.to_string(), "/one two: refused");
	assert_eq!(error.help, None);
}

#[test]
fn help_is_one_line_and_never_empty() {
	let error = HookError::new("refused");
	assert_eq!(
		error.clone().with_help("run:\n\n\tgit config\n").help,
		Some("run: git config".to_owned())
	);
	assert_eq!(error.with_help(" \n").help, None);
}
