use std::collections::BTreeMap;
use std::ffi::OsString;

use capture::Call;

use crate::ShellRequest;
use crate::git_folder::is_git;
use crate::git_setting::git_setting_list;
use crate::key_file::KeyFile;
use crate::work_folder::WorkFolder;

pub(crate) const TEMPORARY_VARIABLE: &str = "TMPDIR";

const FEATURE: &str = "nix-command flakes";
const NO_PROMPT: &str = "00";
const PRINT_ENV: &str = r#"command env -0 >|"$1""#;
const RUN_INTO_FILE: &str = r#"exec "${@:3}" >"$1" 2>"$2""#;

pub(crate) fn develop_call(
	request: &ShellRequest<'_>,
	work: &WorkFolder,
	env: &BTreeMap<OsString, OsString>,
) -> Call {
	let call = Call::new("bash", request.root)
		.argument_list(["-c", RUN_INTO_FILE, "bash"])
		.argument_list([work.output(), work.error()])
		.argument_list(["nix", "--extra-experimental-features", FEATURE, "develop"])
		.argument(flake_reference(request))
		.argument_list(["--no-update-lock-file", "--profile"])
		.argument(KeyFile::of(request).profile())
		.argument_list(["--command", "bash", "-c", PRINT_ENV, "bash"])
		.argument(work.environment())
		.env_clear()
		.env(TEMPORARY_VARIABLE, work.path());
	env.iter()
		.fold(call, |extended, (name, value)| extended.env(name, value))
}

pub(crate) fn handed_env(
	request: &ShellRequest<'_>,
	work: &WorkFolder,
	caller: &dyn Fn(&str) -> Option<OsString>,
	caller_env: BTreeMap<OsString, OsString>,
) -> BTreeMap<OsString, OsString> {
	let private_repository = [
		("GIT_DIR", work.git().into_os_string()),
		("GIT_WORK_TREE", request.root.as_os_str().to_owned()),
	]
	.into_iter()
	.filter(|_| !is_git(request.root));
	caller_env
		.into_iter()
		.chain(
			private_repository
				.chain([("GIT_TERMINAL_PROMPT", OsString::from(NO_PROMPT))])
				.map(|(name, value)| (OsString::from(name), value)),
		)
		.chain(git_setting_list(caller, &work.hook()))
		.collect()
}

fn flake_reference(request: &ShellRequest<'_>) -> String {
	let folder = if is_git(request.root) { "." } else { "path:." };
	request.attribute.map_or_else(
		|| folder.to_owned(),
		|attribute| format!("{folder}#{attribute}"),
	)
}
