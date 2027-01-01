use std::env;
use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

const NAME: &str = "environment-program";
const PROGRAM_MODE: u32 = 0o755;
const TEXT: &str = r#"
shift
if [ "$#" -eq 1 ]; then
	mapfile -d '' -t variable_list </proc/self/environ
	exec 3<>"$1"
	"$remove" -- "$1"
	printf '%s\0' "${variable_list[@]}" >&3
else
	exec "${@:3}" >"$1" 2>"$2"
fi
"#;

pub fn environment_program(folder: &Path, search_path: &OsStr) -> io::Result<PathBuf> {
	let found = |name: &str| {
		env::split_paths(search_path)
			.map(|directory| directory.join(name))
			.find(|path| path.is_file())
			.ok_or(io::ErrorKind::NotFound)
	};
	let program = folder.join(NAME);
	fs::create_dir_all(folder)?;
	fs::write(
		&program,
		format!(
			"#!{bash}\nremove='{remove}'\n{TEXT}",
			bash = found("bash")?.display(),
			remove = found("rm")?.display()
		),
	)?;
	fs::set_permissions(&program, Permissions::from_mode(PROGRAM_MODE))?;
	Ok(program)
}
