use std::ffi::{OsStr, OsString};
use std::path::Path;

use capture::Call;

pub(crate) const NO_PROFILE: &str = "/dev/null";
pub(crate) const PROFILE_FILE_VARIABLE: &str = "LLVM_PROFILE_FILE";
pub(crate) const PROFILE_FOLDER_VARIABLE: &str = "CHECK_RUST_PROFILE_FOLDER";
pub(crate) const TEST_BINARY_VARIABLE: &str = "CHECK_RUST_TEST_BINARY";
const LIST_ARGUMENT: &str = "--list";
const PROFILE_NAME: &str = "%4m.profraw";

#[must_use]
pub fn target_runner_call(
	argument_list: &[OsString],
	variable: &dyn Fn(&str) -> Option<OsString>,
) -> Option<Call> {
	let (program, rest) = argument_list.split_first()?;
	let call = Call::new(program, ".").argument_list(rest);
	let Some(folder) = variable(PROFILE_FOLDER_VARIABLE) else {
		return Some(call);
	};
	if variable(TEST_BINARY_VARIABLE).is_some() {
		return Some(call);
	}
	let binary = binary_folder(Path::new(program));
	let profile = if rest.iter().any(|argument| argument == LIST_ARGUMENT) {
		OsString::from(NO_PROFILE)
	} else {
		Path::new(&folder)
			.join(binary)
			.join(PROFILE_NAME)
			.into_os_string()
	};
	Some(
		call.env(PROFILE_FILE_VARIABLE, profile)
			.env(TEST_BINARY_VARIABLE, binary),
	)
}

pub(crate) fn binary_folder(binary: &Path) -> &OsStr {
	binary.file_name().unwrap_or(binary.as_os_str())
}
