use std::env;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use hook::HookEvent;

const RECORDER: &str = r#"
name="$CHECK_RECORD/$3"
printf '%s\n' "$0" "$PWD" "$@" >"$name.argument"
printf '%s\n' "${GIT_DIR-}" "${GIT_WORK_TREE-}" >"$name.repository"
cat >"$name.stdin"
exit "${CHECK_RESULT:-0}"
"#;

pub(crate) fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").unwrap())
		.map(|directory| directory.join(name))
		.find(|path| path.is_file())
		.unwrap()
}

pub(crate) fn write_legacy_runner(path: &Path, event: HookEvent, legacy: Option<&Path>) {
	let command = legacy.map_or_else(String::new, |found| {
		format!(
			"if [ \"$3\" = {event} ]; then\n\tshift 4\n\t{guard}=1 exec '{found}' \"$@\"\nfi\n",
			event = event.name(),
			found = found.display(),
			guard = hook::GUARD_VARIABLE
		)
	});
	write_program(path, &command);
}

pub(crate) fn write_program(path: &Path, body: &str) {
	let shell = program_on_path("sh");
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, format!("#!{shell}\n{body}", shell = shell.display())).unwrap();
	fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}

pub(crate) fn write_recorder(path: &Path) {
	write_program(path, RECORDER);
}
