use std::ffi::OsStr;
use std::fs::{self, File};
use std::path::Path;
use std::time::SystemTime;

use shell::ShellEnv;

use crate::sandbox::{Sandbox, command, real_program};

const PART: &str = "program tool";

fn copied(sandbox: &Sandbox, program: &str) {
	let place = sandbox.path("opt/tool");
	let draft = sandbox.path("opt/draft");
	fs::create_dir_all(sandbox.path("opt")).unwrap();
	let _: u64 = fs::copy(real_program(program), &draft).unwrap();
	File::open(&draft)
		.unwrap()
		.set_modified(SystemTime::UNIX_EPOCH)
		.unwrap();
	fs::rename(draft, place).unwrap();
}

#[test]
fn upgrade_behind_the_same_path_changes_the_verdict_and_the_part() {
	for (wrapper, target) in [
		(None, "opt/tool"),
		(Some("exec '{tool}' \"$@\""), "bin/tool"),
		(Some("exec \"${0%/*}/../opt/tool\" \"$@\""), "bin/tool"),
	] {
		let mut sandbox = Sandbox::new();
		copied(&sandbox, "bash");
		let real = sandbox.path("opt/tool");
		if let Some(text) = wrapper {
			drop(sandbox.script(target, &text.replace("{tool}", real.to_str().unwrap())));
		}
		let folder = sandbox.path(target).parent().unwrap().to_path_buf();
		sandbox.search_in(&[folder.as_os_str()]);
		let check = command(&["tool"]);
		let before = sandbox.part(&check, PART);
		let version = sandbox.run(&check, &["tool", "--version"]).text();
		assert!(version.contains("bash"), "{version}");
		assert_eq!(sandbox.part(&check, PART), before);
		copied(&sandbox, "git");
		assert_ne!(sandbox.run(&check, &["tool", "--version"]).text(), version);
		assert_ne!(sandbox.part(&check, PART), before);
	}
}

#[test]
fn program_that_is_keyed_is_the_one_that_runs() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.write("file", ""));
	drop(sandbox.write("plain/tool", "echo plain"));
	drop(sandbox.script("root/near/tool", "echo relative"));
	let folder_list = ["file", "absent", "plain", "one", "two"].map(|name| sandbox.path(name));
	for name in ["one", "two"] {
		drop(sandbox.script(&format!("{name}/tool"), &format!("echo {name}")));
	}
	let check = command(&["tool"]);
	let mut entry_list: Vec<&OsStr> = vec![OsStr::new("near"), OsStr::new("")];
	entry_list.extend(folder_list.iter().map(|folder| folder.as_os_str()));
	sandbox.search_in(&entry_list);
	assert_eq!(sandbox.run(&check, &["tool"]).text(), "one");
	let part = sandbox.part(&check, PART);
	sandbox.search_in(&[folder_list[3].as_os_str()]);
	assert_eq!(sandbox.part(&check, PART), part);
}

#[test]
fn linked_program_is_found_after_the_dev_shell() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.script("bin/tool", "echo caller"));
	drop(sandbox.script("bin/both", "echo caller"));
	drop(sandbox.script("bin/hidden", "echo hidden"));
	drop(sandbox.script("shell/both", "echo shell"));
	let bin = sandbox.path("bin");
	sandbox.search_in(&[bin.as_os_str()]);
	sandbox.shell = Some(ShellEnv {
		path_list: vec![sandbox.path("shell")],
		..ShellEnv::default()
	});
	let check = command(&["tool"]);
	assert_eq!(sandbox.run(&check, &["tool"]).text(), "caller");
	fs::remove_file(sandbox.path("private/link/tool")).unwrap();
	assert_eq!(sandbox.run(&check, &["both"]).text(), "shell");
	fs::remove_file(sandbox.path("private/link/tool")).unwrap();
	assert_eq!(sandbox.run(&check, &["hidden"]).code, Some(127_i32));
}

#[test]
fn program_of_the_nix_store_is_its_name_there() {
	let mut sandbox = Sandbox::new();
	let bash = fs::canonicalize(real_program("bash")).unwrap();
	let Ok(inside) = bash.strip_prefix("/nix/store") else {
		return;
	};
	sandbox.link("one/tool", &bash);
	sandbox.link("two/tool", "../one/tool");
	let folder = sandbox.path("two");
	sandbox.search_in(&[folder.as_os_str()]);
	assert_eq!(
		Path::new(&sandbox.part(&command(&["tool"]), PART)),
		Path::new(inside.iter().next().unwrap())
	);
}
