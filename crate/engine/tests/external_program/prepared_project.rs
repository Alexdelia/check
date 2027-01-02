use std::fs;
use std::os::unix::fs::symlink;

use crate::cargo_project::cargo_project;
use crate::project::Project;

const CARGO: &str = r#"
echo "$* ${CARGO_NET_OFFLINE:-} ${FAR_PROXY:-}" >> "$top/called"
[[ "${1:-}" == metadata ]] || exit 0
[[ -e "$top/behind" && "$*" == *--locked* ]] && { echo "error: cannot update the lock file because --locked was passed" >&2; exit 101; }
[[ "$*" == *--locked* || "$*" == *--no-deps* ]] || echo '# written' >> Cargo.lock
[[ -e "$top/crate" ]] && { echo '{}'; exit 0; }
[[ "$*" == *--offline* ]] && { echo "error: failed to download, but --offline was specified" >&2; exit 101; }
[[ -e "$top/network" ]] && { touch "$top/crate"; echo '{}'; exit 0; }
printf 'error: failed to get a\n\nCaused by:\n  [6] Could not resolve hostname (Could not resolve host: index)\n' >&2
exit 101"#;
const COMMAND_LIST: &str = "[check.one]\ncommand = [\"cargo\", \"clippy\", \"one\"]\n[check.two]\ncommand = [\"cargo\", \"clippy\", \"two\"]\n";
const PROXY: &str = r#"
name="${0##*/}"
if [[ "$name" == rustup ]]; then
	echo "$*" >> "$top/installed"
	[[ -e "$top/network" ]] || { echo "error: no network" >&2; exit 1; }
	touch "$top/toolchain"
	exit 0
fi
[[ -e "$top/toolchain" ]] || { echo "error: toolchain '1.85.0' is not installed" >&2; exit 1; }
[[ "$name" == rustc ]] && { echo "rustc 1.85.0"; echo "host: here"; exit 0; }
echo "$*" >> "$top/called"
exit 0"#;

fn called_list(project: &Project) -> Vec<String> {
	fs::read_to_string(project.path("called"))
		.unwrap_or_default()
		.lines()
		.map(str::to_owned)
		.collect()
}

fn faked() -> Project {
	let project = cargo_project("preset = [\"clippy\", \"rustdoc\"]\n");
	project.tool("cargo", CARGO);
	project.tool("rustc", "echo 'rustc 1.85.0'; echo 'host: here'");
	project
}

fn touch(project: &Project, name: &str) {
	fs::write(project.path(name), "").unwrap();
}

#[test]
fn absent_crates_are_fetched_once_and_later_calls_stay_offline() {
	let mut project = faked();
	project.set("FAR_PROXY", "near");
	touch(&project, "network");
	assert_eq!(project.code(&["run", "full"]), 0_i32);
	let called_list = called_list(&project);
	let metadata_list: Vec<&String> = called_list
		.iter()
		.filter(|line| line.starts_with("metadata") && !line.contains("--no-deps"))
		.collect();

	assert_eq!(metadata_list.len(), 2, "{called_list:?}");
	assert!(!metadata_list[0].contains("near"), "{called_list:?}");
	assert!(metadata_list[1].contains("near"), "{called_list:?}");
	assert!(
		called_list
			.iter()
			.filter(|line| !metadata_list.contains(line))
			.all(|line| line.contains(" true ")),
		"{called_list:?}"
	);
	assert!(called_list.len() > metadata_list.len(), "{called_list:?}");
}

#[test]
fn network_that_is_gone_is_told_once_and_nothing_is_stored() {
	let project = faked();
	let shown = project.shown(&["run", "full"]);
	assert_eq!(project.code(&["run", "full"]), 69_i32, "{shown}");
	assert_eq!(
		shown.matches("Could not resolve host: index").count(),
		1,
		"{shown}"
	);
	assert!(
		called_list(&project)
			.iter()
			.all(|line| line.starts_with("metadata"))
	);
	touch(&project, "network");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
}

#[test]
fn network_is_not_asked_when_it_is_refused() {
	let project = faked();
	touch(&project, "network");

	assert_eq!(project.code(&["run", "full", "offline"]), 69_i32);
	assert!(
		called_list(&project)
			.iter()
			.all(|line| line.contains("--offline"))
	);
}

#[test]
fn old_lock_file_is_1_failure_and_is_repaired() {
	let project = faked();
	for name in ["behind", "crate"] {
		touch(&project, name);
	}
	let shown = project.shown(&["run", "full"]);
	assert_eq!(project.code(&["run", "full"]), 1_i32, "{shown}");
	assert_eq!(shown.matches("behind Cargo.toml").count(), 1, "{shown}");

	drop(project.check(&["run", "full", "fix"]));
	let lock = fs::read_to_string(project.root().join("Cargo.lock")).unwrap();
	assert!(lock.contains("# written"), "{lock}");
}

#[test]
fn absent_toolchain_is_installed_once_before_every_check() {
	let project = cargo_project(COMMAND_LIST);
	project.tool("rustup", PROXY);
	for name in ["cargo", "rustc"] {
		symlink("rustup", project.path("bin").join(name)).unwrap();
	}
	let refused = project.shown(&["run", "full"]);
	assert_eq!(
		project.code(&["run", "full", "offline"]),
		69_i32,
		"{refused}"
	);
	assert_eq!(project.line_count("installed"), 1, "{refused}");
	assert_eq!(project.line_count("called"), 0, "{refused}");
	assert!(
		refused.contains("rustup toolchain install 1.85.0"),
		"{refused}"
	);
	touch(&project, "network");

	assert_eq!(project.code(&["run", "full"]), 0_i32);
	assert_eq!(project.line_count("installed"), 2);
}
