use std::fs::{self, File};
use std::os::fd::AsRawFd as _;
use std::path::Path;

use crate::named_file::{named_under_root, value_list};
use crate::test_support::bench::Bench;

fn assert_counts(command: &str, file_list: &[&str], named: &str) {
	let all: Vec<(&str, &str)> = file_list.iter().map(|name| (*name, "1")).collect();
	let bench = Bench::new(
		&format!("[check.a]\ncommand = [{command}]\nfile = [\"*.txt\"]\ninput = []\n"),
		&all,
	);
	bench.disk.write("a.txt", "");
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"], "{command}");
	bench.disk.write(named, "2");
	assert!(
		bench.outcome()[0].starts_with("a run a.txt"),
		"{command} does not see {named}"
	);
}

#[test]
fn file_named_by_an_argument_counts() {
	for command in [
		"\"x\", \"dx/a.toml\"",
		"\"x\", \"./dx/a.toml\"",
		"\"x\", \"--config=dx/a.toml\"",
		"\"x\", \"{root}/dx/a.toml\"",
		"\"x\", \"--map={root}/b,{root}/dx/a.toml\"",
		"\"x\", \"dx\"",
		"\"x\", \"--path=dx/\"",
		"\"x\", \"{root}/dx\"",
		"\"x\", \"--path={root}/dx\"",
		"\"dx/a.toml\"",
		"\"{root}/dx/a.toml\"",
	] {
		assert_counts(command, &["dx/a.toml", "b"], "dx/a.toml");
	}
}

#[test]
fn file_beside_the_project_counts() {
	for command in [
		"\"x\", \"../beside\"",
		"\"x\", \"{root}/../beside\"",
		"\"x\", \"--config={root}/../beside\"",
		"\"../beside\"",
		"\"{root}/../beside\"",
	] {
		assert_counts(command, &["../beside"], "../beside");
	}
}

#[test]
fn stream_of_the_process_is_not_a_file_of_the_check() {
	let folder = tempfile::tempdir().unwrap();
	let path = folder.path().join("output");
	let output = File::create(&path).unwrap();
	let bench = Bench::new(
		&format!(
			"[check.a]\ncommand = [\"x\", \"--output=/dev/fd/{number}\"]\nfile = [\"*.txt\"]\ninput = []\n",
			number = output.as_raw_fd()
		),
		&[("a.txt", "")],
	);
	bench.pass();
	fs::write(path, "a line of the report").unwrap();
	assert_eq!(bench.outcome(), ["a passed 1"]);
}

#[test]
fn file_in_shared_memory_counts() {
	let folder = tempfile::tempdir_in("/dev/shm").unwrap();
	let path = folder.path().join("list");
	fs::write(&path, "1").unwrap();
	let bench = Bench::new(
		&format!(
			"[check.a]\ncommand = [\"x\", \"{path}\"]\nfile = [\"*.txt\"]\ninput = []\n",
			path = path.display()
		),
		&[("a.txt", "")],
	);
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	fs::write(path, "2").unwrap();
	assert!(bench.outcome()[0].starts_with("a run a.txt"));
}

#[test]
fn device_is_not_a_file_of_the_check() {
	let bench = Bench::new(
		"[check.a]\ncommand = [\"x\", \"/dev/null\", \"/dev/tty\", \"/proc/self/fd/1\"]\nfile = [\"*.txt\"]\ninput = []\n",
		&[("a.txt", "")],
	);
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
}

#[test]
fn argument_is_read_from_the_directory_of_the_check() {
	let bench = Bench::new(
		"[check.a]\ncommand = [\"x\", \"a.toml\", \"../b.toml\"]\ndirectory = \"in\"\nfile = [\"*.txt\"]\ninput = []\n",
		&[
			("a.txt", ""),
			("a.toml", ""),
			("in/a.toml", ""),
			("b.toml", ""),
		],
	);
	bench.pass();
	bench.disk.write("a.toml", "2");
	assert_eq!(bench.outcome(), ["a passed 1"]);
	for named in ["in/a.toml", "b.toml"] {
		bench.disk.write(named, "2");
		assert!(bench.outcome()[0].starts_with("a run "), "{named}");
		bench.pass();
	}
}

#[test]
fn file_behind_links_counts() {
	let bench = Bench::new(
		"[check.a]\ncommand = [\"x\"]\ninput = [\"*.lnk\"]\n",
		&[("real/one", "1"), ("real/deep/two", "1"), ("other", "1")],
	);
	bench.disk.link("folder.lnk", "real");
	bench.disk.link("chain.lnk", "middle");
	bench.disk.link("middle", "other");
	bench.disk.link("loop.lnk", "loop.lnk");
	bench.disk.link("gone.lnk", "nowhere");
	bench.disk.link("outside.lnk", "../outside");
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	for (name, reason) in [
		("other", "chain.lnk"),
		("nowhere", "gone.lnk"),
		("../outside", "outside.lnk"),
		("real/one", "folder.lnk"),
		("real/deep/new", "folder.lnk"),
	] {
		bench.disk.write(name, "2");
		assert_eq!(
			bench.outcome(),
			[format!("a run project: input {reason} changed")],
			"{name}"
		);
		bench.pass();
	}
}

#[test]
fn linked_folder_brings_the_check_in_scope() {
	let mut bench = Bench::new(
		"[check.a]\ncommand = [\"x\"]\nmarker = \"folder.lnk\"\ninput = [\"*.lnk\"]\n",
		&[("real/one", "1"), ("real/two", "1")],
	);
	bench.disk.link("folder.lnk", "real");
	bench.as_base();
	assert_eq!(bench.outcome(), ["a skipped Untouched"]);
	bench.disk.remove("real/two");
	assert_eq!(bench.outcome(), ["a run /: new"]);
}

#[test]
fn unreadable_file_beside_the_project_is_no_error() {
	let bench = Bench::new(
		"[check.a]\ncommand = [\"x\", \"../beside\"]\nfile = [\"*.txt\"]\ninput = []\n",
		&[("../beside", "1"), ("a.txt", "a")],
	);
	bench.disk.mode("../beside", 0o000);
	bench.pass();
	assert_eq!(bench.outcome(), ["a passed 1"]);
	bench.disk.mode("../beside", 0o600);
	assert!(bench.outcome()[0].starts_with("a run "));
	bench.pass();
	bench.disk.mode("../beside", 0o700);
	assert!(bench.outcome()[0].starts_with("a run "));
	fs::remove_file(bench.disk.path("../beside")).unwrap();
	assert!(bench.outcome()[0].starts_with("a run "));
}

#[test]
fn values_are_taken_whole_and_after_the_first_equal_sign() {
	assert_eq!(
		value_list("--a=b=c").collect::<Vec<_>>(),
		["--a=b=c", "b=c"]
	);
	assert_eq!(value_list("--a=").collect::<Vec<_>>(), ["--a="]);
	assert_eq!(
		named_under_root(b"/r/a b:/r/c:/rr/d:/r/../e", Path::new("/r"))
			.iter()
			.map(|path| path.display().to_string())
			.filter(|path| !path.contains(':'))
			.collect::<Vec<_>>(),
		["a", "c"]
	);
}
