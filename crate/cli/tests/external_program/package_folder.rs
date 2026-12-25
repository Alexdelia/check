use std::env;
use std::fs;
use std::iter::once;
use std::os::unix::fs::PermissionsExt as _;

use crate::project::{Ended, Project, ended, program_on_path};

const TYPE_CHECK: &str = r#"
echo run >>"$top/ty.log"
echo '{ "version": "2.1.0", "runs": [] }'
"#;

fn project() -> Project {
	let project = Project::new(&[("check.toml", "preset = [\"ty\"]\n"), ("a.py", "a = 1\n")]);
	fs::create_dir_all(project.outside("bin")).unwrap();
	for (name, body) in [("python3", ""), ("ty", TYPE_CHECK)] {
		let path = project.outside("bin").join(name);
		fs::write(
			&path,
			format!(
				"#!{bash}\ntop={top}\n{body}",
				bash = program_on_path("bash").display(),
				top = project.outside("").display()
			),
		)
		.unwrap();
		fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
	}
	project
}

fn run(project: &Project, package_folder: &str, argument_list: &[&str]) -> Ended {
	let known = env::var_os("PATH").unwrap();
	let search_path =
		env::join_paths(once(project.outside("bin")).chain(env::split_paths(&known))).unwrap();
	ended(
		project
			.command(&project.root())
			.env("PATH", search_path)
			.env("PYTHONPATH", package_folder)
			.args(["--full"])
			.args(argument_list),
	)
}

fn run_count(project: &Project) -> usize {
	fs::read_to_string(project.outside("ty.log"))
		.unwrap_or_default()
		.lines()
		.count()
}

#[test]
fn packages_outside_of_the_store_are_read_again_each_time() {
	let project = project();
	let quiet = run(&project, "/venv/lib", &[]);
	let verbose = run(&project, "/venv/lib", &["--verbose"]);
	let told = |ended: &Ended| {
		format!(
			"{output}{error}",
			output = ended.output,
			error = ended.error
		)
		.matches("PYTHONPATH leads out of /nix/store")
		.count()
	};

	assert_eq!(
		(quiet.code, verbose.code),
		(Some(0_i32), Some(0_i32)),
		"{verbose:?}"
	);
	assert_eq!((told(&quiet), told(&verbose)), (0, 1), "{verbose:?}");
	assert_eq!(run_count(&project), 2);
}

#[test]
fn packages_of_the_store_never_change() {
	let project = project();
	for _ in 0_u32..2 {
		let ended = run(&project, "/nix/store/a/lib", &[]);
		assert_eq!(ended.code, Some(0_i32), "{ended:?}");
	}
	assert_eq!(run_count(&project), 1);
}
