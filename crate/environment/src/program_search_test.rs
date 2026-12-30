use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use crate::test_support::{Sandbox, command, preset_command};

const PATH: &str = "PATH";

#[test]
fn every_missing_program_is_told() {
	let sandbox = Sandbox::new();
	drop(sandbox.program("bin/b", "b"));
	fs::create_dir_all(sandbox.path("bin/folder")).unwrap();
	drop(sandbox.write("bin/plain", "no execute bit"));
	drop(sandbox.link("bin/loop", "loop"));
	drop(sandbox.link("bin/gone", "absent"));
	let mut check = command(&["a"]);
	if let setting::Kind::Command(tool) = &mut check.kind {
		tool.program_list = ["b", "folder", "plain", "loop", "gone", "/absent/x"]
			.map(str::to_owned)
			.to_vec();
	}
	let environment = sandbox.environment(&check);
	assert_eq!(
		environment.missing_list,
		["a", "folder", "plain", "loop", "gone", "/absent/x"]
	);
	assert!(environment.part_map.contains_key("program b"));
}

#[test]
fn optional_program_counts_when_it_is_there_and_is_never_missing() {
	let sandbox = Sandbox::new();
	drop(sandbox.program("bin/tool", "tool"));
	let mut check = preset_command(&["tool"]);
	if let setting::Kind::Command(tool) = &mut check.kind {
		tool.optional_program_list.push("extra".to_owned());
	}
	let alone = sandbox.environment(&check);
	assert_eq!(alone.missing_list, Vec::<String>::new());
	assert!(!alone.part_map.contains_key("program extra"));
	drop(sandbox.program("bin/extra", "extra"));
	assert!(
		sandbox
			.environment(&check)
			.part_map
			.contains_key("program extra")
	);
}

#[test]
fn first_entry_that_holds_a_real_program_wins() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("a-file", ""));
	drop(sandbox.write("plain/tool", "not a program"));
	drop(sandbox.program("one/tool", "one"));
	drop(sandbox.program("two/tool", "two"));
	let check = preset_command(&["tool"]);
	let part = |place: &Sandbox| place.part(&check, "program tool");
	sandbox.search_in(&["two"]);
	let two = part(&sandbox);
	sandbox.search_in(&["one"]);
	let one = part(&sandbox);
	assert_ne!(one, two);
	sandbox.search_in(&["a-file", "absent", "plain", "one", "two"]);
	assert_eq!(part(&sandbox), one);
	sandbox.search_in(&["two", "one"]);
	assert_eq!(part(&sandbox), two);
}

#[test]
fn relative_entry_is_never_searched() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("work/one/bin/tool", "x"));
	sandbox.set(PATH, "bin:.:");
	let check = command(&["tool"]);
	assert_eq!(sandbox.environment(&check).missing_list, ["tool"]);
	assert_eq!(
		sandbox.variable_map(&check)[OsStr::new(PATH)],
		"/private/link"
	);
}

#[test]
fn program_only_the_caller_has_is_linked_after_the_shell() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("shell/both", "shell"));
	drop(sandbox.program("bin/both", "caller"));
	let own = sandbox.program("bin/own", "own");
	sandbox.shell_with(&["shell"], &[]);
	let shell_only = preset_command(&["both"]);
	assert_eq!(sandbox.environment(&shell_only).link_list.len(), 0);
	assert_eq!(
		sandbox.variable_map(&shell_only)[OsStr::new(PATH)],
		sandbox.path("shell")
	);
	let mut check = preset_command(&["both"]);
	if let setting::Kind::Command(tool) = &mut check.kind {
		tool.program_list.push("own".to_owned());
	}
	assert_eq!(sandbox.environment(&check).link_list, [own]);
	assert_eq!(
		Path::new(&sandbox.variable_map(&check)[OsStr::new(PATH)]),
		Path::new(&format!(
			"{shell}:/private/link",
			shell = sandbox.path("shell").display()
		))
	);
	let with_shell = sandbox.part(&check, "program both");
	sandbox.shell = None;
	assert_ne!(sandbox.part(&check, "program both"), with_shell);
	assert_eq!(sandbox.environment(&check).link_list.len(), 0);
}

#[test]
fn program_of_the_project_found_on_the_path_is_named() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("work/one/dx/bin/tool", "x"));
	sandbox.shell_with(&["work/one/dx/bin"], &[]);
	let environment = sandbox.environment(&command(&["tool"]));
	assert_eq!(environment.project_program_list, [Path::new("dx/bin/tool")]);
	assert!(environment.part_map.contains_key("program tool"));
}
