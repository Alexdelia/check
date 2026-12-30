use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::cached_env::cached_env_at;
use crate::test_support::{ShellSandbox, environment};
use crate::{ShellEnv, ShellRequest, cached_env};

const VARIABLE_LIST: [&str; 4] = [
	"DX_DIR=ROOT/dx",
	"PATH=ROOT/bin:STORE/abc-typos/bin:/BIN",
	"RUST_SRC_PATH=STORE/def-source/lib",
	"XDG_DATA_DIRS=STORE/other-doc/share",
];

fn built(sandbox: &ShellSandbox, root: &Path, variable_list: &[&str]) -> ShellEnv {
	let request = ShellRequest {
		root,
		..sandbox.request("key")
	};
	let nix = sandbox.nix(variable_list);
	sandbox.build(&nix, &request).unwrap()
}

fn read(sandbox: &ShellSandbox, root: &Path) -> Option<ShellEnv> {
	cached_env(&ShellRequest {
		root,
		..sandbox.request("key")
	})
}

fn sandbox() -> ShellSandbox {
	let sandbox = ShellSandbox::new();
	drop(sandbox.add_store_path("abc-typos"));
	drop(sandbox.add_store_path("def-source"));
	drop(built(&sandbox, sandbox.root(), &VARIABLE_LIST));
	sandbox
}

#[test]
fn nothing_stored_is_none() {
	assert_eq!(cached_env(&ShellSandbox::new().request("key")), None);
}

#[test]
fn another_worktree_gets_its_own_root() {
	let sandbox = sandbox();
	let other = sandbox.add_root("other tree");
	let env = read(&sandbox, &other).unwrap();
	assert_eq!(
		env.path_list,
		[other.join("bin"), sandbox.store().join("abc-typos/bin")]
	);
	assert_eq!(
		env.variable_map[OsStr::new("DX_DIR")],
		other.join("dx").as_os_str()
	);
}

#[test]
fn collected_store_path_invalidates() {
	for name in ["abc-typos", "def-source"] {
		let sandbox = sandbox();
		fs::remove_dir(sandbox.store().join(name)).unwrap();
		assert_eq!(cached_env(&sandbox.request("key")), None, "{name}");
	}
}

#[test]
fn other_key_attribute_format_or_broken_file_is_none() {
	let mut sandbox = sandbox();
	assert!(cached_env(&sandbox.request("key")).is_some());
	assert_eq!(cached_env(&sandbox.request("other")), None);
	sandbox.set_attribute(Some("ci"));
	assert_eq!(cached_env(&sandbox.request("key")), None);
	sandbox.set_attribute(None);
	let path = sandbox.directory().join("key.json");
	let text = fs::read_to_string(&path).unwrap();
	fs::write(&path, text.replace("\"format\":3", "\"format\":2")).unwrap();
	assert_eq!(cached_env(&sandbox.request("key")), None);
	fs::write(&path, text.trim_end_matches('}')).unwrap();
	assert_eq!(cached_env(&sandbox.request("key")), None);
}

#[test]
fn environment_of_a_folder_without_git_never_serves_a_worktree() {
	let sandbox = sandbox();
	fs::create_dir_all(sandbox.root().join(".git")).unwrap();
	assert_eq!(read(&sandbox, sandbox.root()), None);
	drop(built(&sandbox, sandbox.root(), &VARIABLE_LIST));
	assert!(read(&sandbox, sandbox.root()).is_some());
	fs::remove_dir(sandbox.root().join(".git")).unwrap();
	assert!(read(&sandbox, sandbox.root()).is_some());
}

#[test]
fn git_folders_of_a_linked_worktree_follow_the_reader() {
	let sandbox = ShellSandbox::new();
	let main = sandbox.root();
	let one = sandbox.add_linked_root("one");
	let two = sandbox.add_linked_root("two");
	let env = built(
		&sandbox,
		&one,
		&["CD=ROOT/.git", "GD=ROOT/.git/worktrees/one", "PATH=/BIN"],
	);
	let folder_list = |found: &ShellEnv| {
		["CD", "GD"].map(|name| Path::new(&found.variable_map[OsStr::new(name)]).to_path_buf())
	};
	let common = main.join(".git");
	assert_eq!(
		folder_list(&env),
		[common.clone(), common.join("worktrees/one")]
	);
	assert_eq!(
		folder_list(&read(&sandbox, &two).unwrap()),
		[common.clone(), common.join("worktrees/two")]
	);
	assert_eq!(
		folder_list(&read(&sandbox, main).unwrap()),
		[common.clone(), common]
	);
}

#[test]
fn git_folder_of_the_main_worktree_never_serves_a_linked_one() {
	for (value, serves_linked) in [
		("GD=ROOT/.git", false),
		("CD=.git", false),
		("HOOK=.git/hooks", false),
		("IGNORE=.gitignore", true),
		("TOP=ROOT", true),
	] {
		let sandbox = ShellSandbox::new();
		let linked = sandbox.add_linked_root("linked");
		let other = sandbox.add_root("other");
		fs::create_dir_all(other.join(".git")).unwrap();
		drop(built(&sandbox, sandbox.root(), &[value, "PATH=/BIN"]));
		assert_eq!(read(&sandbox, &linked).is_some(), serves_linked, "{value}");
		assert!(read(&sandbox, &other).is_some(), "{value}");
	}
}

#[test]
fn private_hook_folder_is_never_named() {
	let sandbox = ShellSandbox::new();
	let linked = sandbox.add_linked_root("linked");
	let variable_list = [
		"GIT_CONFIG_COUNT=1",
		"GIT_CONFIG_KEY_0=core.hooksPath",
		"GIT_CONFIG_PARAMETERS='core.hooksPath=/set/by/the/hook'",
		"GIT_CONFIG_VALUE_0=/set/by/the/hook",
		"HOOK=WORK/hook",
		"PATH=/BIN",
	];
	let env = built(&sandbox, &linked, &variable_list);
	let hook = sandbox.root().join(".git/hooks");
	let expected = environment(&[("HOOK", hook.to_str().unwrap())]);
	assert_eq!(env.variable_map, expected);
	assert_eq!(read(&sandbox, &linked).unwrap().variable_map, expected);
}

#[test]
fn read_keeps_a_used_environment_young() {
	let sandbox = sandbox();
	let path = sandbox.directory().join("key.json");
	let used = SystemTime::UNIX_EPOCH
		.checked_add(Duration::from_hours(10))
		.unwrap();
	File::open(&path).unwrap().set_modified(used).unwrap();
	let request = sandbox.request("key");
	let modified_after = |age| {
		let now = used.checked_add(age).unwrap();
		assert!(cached_env_at(&request, now).is_some());
		fs::metadata(&path).unwrap().modified().unwrap()
	};
	assert_eq!(modified_after(Duration::from_hours(1)), used);
	let later = Duration::from_secs(3601);
	assert_eq!(modified_after(later), used.checked_add(later).unwrap());
	assert!(cached_env(&request).is_some());
	assert!(fs::metadata(&path).unwrap().modified().unwrap() > used.checked_add(later).unwrap());
}

#[test]
fn environment_that_does_not_serve_is_no_use() {
	let mut sandbox = sandbox();
	let path = sandbox.directory().join("key.json");
	File::open(&path)
		.unwrap()
		.set_modified(SystemTime::UNIX_EPOCH)
		.unwrap();
	sandbox.set_attribute(Some("ci"));
	assert_eq!(cached_env(&sandbox.request("key")), None);
	assert_eq!(
		fs::metadata(&path).unwrap().modified().unwrap(),
		SystemTime::UNIX_EPOCH
	);
}

#[test]
fn private_repository_of_a_snapshot_is_never_named() {
	let sandbox = ShellSandbox::new();
	let env = built(
		&sandbox,
		sandbox.root(),
		&["GD=WORK/git", "GIT_DIR=WORK/git", "PATH=/BIN"],
	);
	assert_eq!(env.variable_map.len(), 1);
	let other = sandbox.add_root("other");
	assert_eq!(
		read(&sandbox, &other).unwrap().variable_map[OsStr::new("GD")],
		other.join(".git").as_os_str()
	);
}

#[test]
fn temporary_folder_of_the_shell_becomes_the_one_of_the_reader() {
	let sandbox = ShellSandbox::new();
	let env = built(
		&sandbox,
		sandbox.root(),
		&[
			"FLAGS=--strict --cache WORK/nix-shell.1/c",
			"OWN=WORK/x",
			"PATH=WORK/nix-shell.1/bin:/s:/BIN",
			"TMPDIR=WORK/nix-shell.1",
		],
	);
	let temporary = sandbox.temporary().to_str().unwrap();
	assert_eq!(env.path_list, [Path::new("/s")]);
	assert_eq!(
		env.variable_map,
		environment(&[
			("FLAGS", &format!("--strict --cache {temporary}/c")),
			("OWN", &format!("{temporary}/x")),
		])
	);
}
