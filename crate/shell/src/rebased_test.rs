use std::path::{Path, PathBuf};

use crate::ShellEnv;
use crate::test_support::{ShellSandbox, environment};

fn env(path_list: &[&str], variable_list: &[(&str, &str)]) -> ShellEnv {
	ShellEnv {
		path_list: path_list.iter().map(PathBuf::from).collect(),
		variable_map: environment(variable_list),
		..ShellEnv::default()
	}
}

fn built_in(root: &str) -> ShellEnv {
	env(
		&[&format!("{root}/bin"), "/s/bin"],
		&[
			("CFLAGS", &format!("-I{root}/x -L{root}")),
			("LINES", &format!("a\nb={root}/y\n{root}")),
			("MIRROR", "/mnt/a/repo:/a/repository"),
			("TOP", root),
		],
	)
}

#[test]
fn folder_moves_in_entries_and_values_only_as_a_whole_path() {
	let moved = built_in("/a/repo").rebased(Path::new("/a/repo"), Path::new("{root}"));
	assert_eq!(moved, built_in("{root}"));
}

#[test]
fn trailing_slash_changes_nothing() {
	let from = env(&["/a/repo/bin"], &[("TOP", "/a/repo/")]);
	assert_eq!(
		from.rebased(Path::new("/a/repo/"), Path::new("/b/")),
		env(&["/b/bin"], &[("TOP", "/b/")])
	);
}

#[test]
fn sibling_that_continues_the_name_stays() {
	let sandbox = ShellSandbox::new();
	let sibling = sandbox.add_root("repo copy");
	let from = env(&[], &[("TOP", sibling.to_str().unwrap())]);
	assert_eq!(from.rebased(sandbox.root(), Path::new("/b")), from);
}

#[test]
fn folder_that_holds_everything_or_nothing_is_never_replaced() {
	let from = env(&["/s/bin"], &[("NAME", "a / b")]);
	for folder in ["", "/"] {
		assert_eq!(from.rebased(Path::new(folder), Path::new("/b")), from);
	}
}

#[test]
fn moving_back_gives_the_same_environment() {
	let from = built_in("/a/repo");
	let there = from.rebased(Path::new("/a/repo"), Path::new("/run/snapshot"));
	assert_ne!(there, from);
	assert_eq!(
		there.rebased(Path::new("/run/snapshot"), Path::new("/a/repo")),
		from
	);
}

#[test]
fn folder_of_the_tool_moves_with_the_others() {
	let env = ShellEnv {
		path_list: vec!["/a/repo/bin".into(), "/usr/bin".into()],
		tool_folder_list: Some(vec!["/a/repo/bin".into()]),
		..ShellEnv::default()
	};
	let moved = env.rebased(Path::new("/a/repo"), Path::new("/b"));
	assert_eq!(moved.own_folder_list(), [Path::new("/b/bin")]);
}
