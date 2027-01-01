use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::PathBuf;

use setting::{Check, Kind, Promise};

use crate::Place;
use crate::test_support::{Sandbox, command, preset_command};

const SECRET: &str = "hunter2";

fn changed_set(
	before: &BTreeMap<String, String>,
	after: &BTreeMap<String, String>,
) -> BTreeSet<String> {
	before
		.keys()
		.chain(after.keys())
		.filter(|name| before.get(*name) != after.get(*name))
		.cloned()
		.collect()
}

fn full_check() -> Check {
	let mut check = command(&["nix"]);
	if let Kind::Command(tool) = &mut check.kind {
		tool.home_config_list = vec![".tool.toml".to_owned()];
	}
	check.pass_env_list = vec!["PASSED_*".to_owned(), "SINGLE".to_owned()];
	drop(
		check
			.env_map
			.insert("OWN".to_owned(), "{root}/x".to_owned()),
	);
	check
}

fn full_sandbox() -> Sandbox {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("bin/nix", "one"));
	sandbox.set("RUSTFLAGS", "-O");
	sandbox.set("NIX_CONFIG", "a = 1");
	sandbox.set("PASSED_A", "a");
	sandbox
}

#[test]
fn each_source_changes_its_own_part() {
	type Change = fn(&mut Sandbox, &mut Check);
	let change_list: [(&str, Change); 14] = [
		("program nix", |sandbox, _| {
			drop(sandbox.program("bin/nix", "two"));
		}),
		("path", |sandbox, _| sandbox.search_in(&["bin", "home"])),
		("environment RUSTFLAGS", |sandbox, _| {
			sandbox.set("RUSTFLAGS", "");
		}),
		("environment CC", |sandbox, _| sandbox.set("CC", "clang")),
		("environment NIX_CONFIG", |sandbox, _| {
			sandbox.unset("NIX_CONFIG");
		}),
		("environment NIX_REMOTE", |sandbox, _| {
			sandbox.set("NIX_REMOTE", "daemon");
		}),
		("environment PASSED_A", |sandbox, _| {
			sandbox.set("PASSED_A", "b");
		}),
		("environment PASSED_B", |sandbox, _| {
			sandbox.set("PASSED_B", "");
		}),
		("environment SINGLE", |sandbox, _| sandbox.set("SINGLE", "")),
		("environment OWN", |_, check| {
			drop(check.env_map.insert("OWN".to_owned(), "y".to_owned()));
		}),
		("home .tool.toml", |sandbox, _| {
			drop(sandbox.write("home/.tool.toml", "a"));
		}),
		("home .gitconfig", |sandbox, _| {
			drop(sandbox.write("home/.gitconfig", "a"));
		}),
		("cargo home config.toml", |sandbox, _| {
			drop(sandbox.write("home/.cargo/config.toml", "a"));
		}),
		("nix config", |sandbox, _| {
			drop(sandbox.write("home/.config/nix/nix.conf", "a"));
		}),
	];
	for (name, change) in change_list {
		let mut sandbox = full_sandbox();
		let mut check = full_check();
		let before = sandbox.environment(&check).part_map;
		change(&mut sandbox, &mut check);
		let after = sandbox.environment(&check).part_map;
		assert_eq!(
			changed_set(&before, &after),
			BTreeSet::from([name.to_owned()])
		);
	}
}

#[test]
fn value_of_the_shell_changes_its_own_part() {
	let mut sandbox = Sandbox::new();
	let check = command(&["tool"]);
	sandbox.shell_with(&[], &[("A", OsStr::new("1")), ("B", OsStr::new("1"))]);
	let before = sandbox.environment(&check).part_map;
	sandbox.shell_with(&[], &[("A", OsStr::new("1")), ("B", OsStr::new("2"))]);
	assert_eq!(
		changed_set(&before, &sandbox.environment(&check).part_map),
		BTreeSet::from(["environment B".to_owned()])
	);
}

#[test]
fn caller_that_gives_the_same_tools_gives_the_same_parts() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("bin/tool", "x"));
	let check = preset_command(&["tool"]);
	let one = sandbox.environment(&check).part_map;
	for (name, value) in [
		("TERM", "xterm"),
		("COLUMNS", "80"),
		("PWD", "/x"),
		("GIT_DIR", "/x/.git"),
		("RUST_LOG", "debug"),
		("SSH_AUTH_SOCK", "/x"),
		("HTTPS_PROXY", "http://x"),
	] {
		sandbox.set(name, value);
	}
	sandbox.search_in(&["home", "absent", "bin"]);
	assert_eq!(sandbox.environment(&check).part_map, one);
}

#[test]
fn two_worktrees_of_the_same_content_give_the_same_parts() {
	let mut sandbox = Sandbox::new();
	let mut part_map_list = Vec::new();
	for name in ["work/one", "work/a much longer name"] {
		sandbox.root = sandbox.path(name);
		drop(sandbox.program(&format!("{name}/dx/bin/tool"), "#!/bin/sh\n. ../lib.sh\n"));
		drop(sandbox.write(&format!("{name}/dx/lib.sh"), "lib"));
		let library = sandbox.root.join("lib");
		sandbox.set("PASSED_A", &library);
		sandbox.shell_with(
			&[&format!("{name}/dx/bin"), "shell"],
			&[("DX_DIR", library.as_os_str())],
		);
		part_map_list.push(sandbox.environment(&Check {
			preset: None,
			..{
				let mut check = full_check();
				if let Kind::Command(tool) = &mut check.kind {
					tool.program_list.push("tool".to_owned());
				}
				check
			}
		}));
	}
	assert_eq!(part_map_list[0].part_map, part_map_list[1].part_map);
	assert!(part_map_list[0].part_map.contains_key("program tool"));
}

#[test]
fn value_is_never_written() {
	let mut sandbox = full_sandbox();
	for name in [
		"PASSED_A",
		"SINGLE",
		"API_TOKEN",
		"HTTPS_PROXY",
		"NIX_CONFIG",
	] {
		sandbox.set(name, SECRET);
	}
	sandbox.shell_with(&[], &[("SHELL_TOKEN", OsStr::new(SECRET))]);
	let mut check = full_check();
	drop(check.env_map.insert("OWN".to_owned(), SECRET.to_owned()));
	let environment = sandbox.environment(&check);
	assert!(environment.part_map.contains_key("environment SHELL_TOKEN"));
	let text = format!("{environment:?}");
	assert!(text.contains("SHELL_TOKEN"));
	assert!(!text.contains(SECRET), "{text}");
	assert!(environment.part_map.values().all(|part| part != SECRET));
	assert!(
		!stored_byte_list(sandbox.path("cache"))
			.windows(SECRET.len())
			.any(|window| window == SECRET.as_bytes())
	);
}

fn stored_byte_list(folder: PathBuf) -> Vec<u8> {
	fs::read_dir(folder)
		.into_iter()
		.flatten()
		.map(|entry| entry.unwrap().path())
		.flat_map(|path| {
			if path.is_dir() {
				stored_byte_list(path)
			} else {
				fs::read(path).unwrap()
			}
		})
		.collect()
}

#[test]
fn names_that_are_not_text_keep_their_own_part() {
	let mut sandbox = Sandbox::new();
	let mut check = command(&["tool"]);
	check.pass_env_list = vec!["ODD_*".to_owned()];
	let odd = |byte: u8| OsString::from_vec([b"ODD_".as_slice(), &[byte]].concat());
	sandbox.set(odd(0xfe), "1");
	sandbox.set(odd(0xff), OsStr::from_bytes(b"\xff"));
	let before = sandbox.environment(&check).part_map;
	sandbox.set(odd(0xfe), "2");
	let changed = changed_set(&before, &sandbox.environment(&check).part_map);
	assert_eq!(changed.len(), 1);
	sandbox.set(odd(0xff), OsStr::from_bytes(b"\xfe"));
	assert_eq!(
		changed_set(&before, &sandbox.environment(&check).part_map).len(),
		2
	);
}

#[test]
fn default_environment_can_be_filled_by_hand() {
	let place = Place {
		home: "/h".as_ref(),
		link: "/l".as_ref(),
		root: "/r".as_ref(),
		temporary: "/t".as_ref(),
	};
	let environment = crate::CheckEnvironment {
		missing_list: vec!["a".to_owned()],
		..crate::CheckEnvironment::default()
	};
	assert_eq!(environment.variable_list(&place).len(), 6);
	assert_eq!(environment.withheld_list("AAAA"), Vec::<String>::new());
}

#[test]
fn user_and_folders_of_the_user_are_keyed() {
	let check = preset_command(&["tool"]);
	for name in [
		"HOME",
		"LOGNAME",
		"SSL_CERT_FILE",
		"USER",
		"XDG_CACHE_HOME",
		"XDG_CONFIG_HOME",
		"XDG_DATA_HOME",
		"XDG_RUNTIME_DIR",
		"XDG_STATE_HOME",
	] {
		let mut sandbox = Sandbox::new();
		let before = sandbox.environment(&check).part_map;
		sandbox.set(name, sandbox.path("work"));
		let changed = changed_set(&before, &sandbox.environment(&check).part_map);
		assert!(changed.contains(&format!("environment {name}")), "{name}");
	}
}

#[test]
fn recorded_check_is_known_by_its_variables_and_programs_only() {
	let mut sandbox = full_sandbox();
	let mut environment = |promise: Promise, folder_list: &[&str], config: &str| {
		sandbox.search_in(folder_list);
		fs::write(sandbox.path("home/.gitconfig"), config).unwrap();
		let check = Check {
			promise,
			recorded: true,
			..full_check()
		};
		sandbox.environment(&check)
	};
	let plain = environment(Promise::Absent, &["bin"], "a");
	let moved = environment(Promise::Absent, &["bin", "home"], "b");
	assert_eq!(plain.part_map, moved.part_map);
	assert!(plain.part_map.contains_key("program nix"));
	assert_eq!(plain.unseen_text, None);
	let promised = environment(Promise::Given, &["bin"], "a").unseen_text;
	assert!(promised.is_some());
	assert_ne!(
		promised,
		environment(Promise::Given, &["bin", "home"], "a").unseen_text
	);
	assert_ne!(
		promised,
		environment(Promise::Given, &["bin"], "b").unseen_text
	);
}
