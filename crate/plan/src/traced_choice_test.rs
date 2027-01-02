use std::fs;
use std::path::Path;

use tempfile::TempDir;
use trace::{Access, TestCall, Trace};

use crate::traced_choice::traced_choice;

fn call(word_list: &[&str], added: Option<&str>) -> TestCall {
	TestCall {
		added_option: added.map(str::to_owned),
		word_list: word_list.iter().map(|&word| word.to_owned()).collect(),
	}
}

fn choice(folder: &Path, read_list: &[&str], test_call: TestCall) -> Option<String> {
	traced_choice(&Trace {
		access_map: read_list
			.iter()
			.map(|name| (folder.join(name), Access::Read))
			.collect(),
		test_call_list: vec![call(&["python3", "-c", "1"], None), test_call],
		..Trace::default()
	})
}

#[test]
fn option_of_a_started_process_is_found() {
	let folder = TempDir::new().unwrap();
	for (word_list, added, wanted) in [
		(&["python3", "-m", "pytest", "--lf"][..], None, Some("--lf")),
		(&["/v/bin/pytest", "--sw-skip"], None, Some("--sw-skip")),
		(&["pytest"], Some("-q --sw"), Some("--sw")),
		(
			&["bash", "/b/bats", "--filter-status", "failed"],
			None,
			Some("--filter-status"),
		),
		(&["python3", "tool.py", "--lf"], Some("--lf"), None),
		(&["pytest", "-q"], None, None),
	] {
		assert_eq!(
			choice(folder.path(), &[], call(word_list, added)).as_deref(),
			wanted,
			"{word_list:?}"
		);
	}
}

#[test]
fn option_in_a_configuration_the_run_read_is_found() {
	let folder = TempDir::new().unwrap();
	for name in ["pytest.ini", "own.ini"] {
		fs::write(folder.path().join(name), "[pytest]\naddopts = --lf\n").unwrap();
	}
	let found = |word_list: &[&str], added: Option<&str>, name: &str| {
		choice(folder.path(), &[name, "bin/pytest"], call(word_list, added))
	};
	for (word_list, added, name, wanted) in [
		(&["pytest"][..], None, "pytest.ini", Some("--lf")),
		(
			&["pytest", "-c", "ci/own.ini"],
			None,
			"own.ini",
			Some("--lf"),
		),
		(&["pytest"], Some("-c own.ini"), "own.ini", Some("--lf")),
		(&["pytest"], None, "own.ini", None),
		(
			&["pytest"],
			None,
			".pytest_cache/v/cache/stepwise",
			Some("--stepwise"),
		),
		(&["pytest"], None, ".pytest_cache/v/cache/lastfailed", None),
	] {
		assert_eq!(
			found(word_list, added, name).as_deref(),
			wanted,
			"{word_list:?} {name}"
		);
	}
}

#[test]
fn option_handed_to_a_program_that_runs_pytest_is_found() {
	let folder = TempDir::new().unwrap();
	let pytest = "lib/_pytest/main.py";
	for (word_list, added, read, wanted) in [
		(
			&["python3", "run.py", "-q", "--lf"][..],
			None,
			pytest,
			Some("--lf"),
		),
		(&["./run", "--sw-skip"], None, pytest, Some("--sw-skip")),
		(
			&["python3", "run.py"],
			Some("-q --sw"),
			pytest,
			Some("--sw"),
		),
		(&["python3", "run.py", "-q"], None, pytest, None),
		(&["python3", "run.py", "--lf"], Some("--lf"), "run.py", None),
	] {
		assert_eq!(
			choice(folder.path(), &[read], call(word_list, added)).as_deref(),
			wanted,
			"{word_list:?} {read}"
		);
	}
}
