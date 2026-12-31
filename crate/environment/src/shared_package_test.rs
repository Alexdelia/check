use std::fs;

use crate::test_support::{Sandbox, command, of_kind, preset_command};
use crate::{ImportedSource, PackageChange, SharedPackage};

const SITE: &str = "work/one/.venv/lib/python3.13/site-packages";
const USER_SITE: &str = "home/.local/lib/python3.13/site-packages";

fn editable() -> Sandbox {
	let sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	fs::create_dir_all(sandbox.root.join("src")).unwrap();
	drop(sandbox.write(
		&format!("{SITE}/own.pth"),
		sandbox.root.join("src").to_str().unwrap(),
	));
	sandbox
}

fn shared(sandbox: &Sandbox, argv: &[&str]) -> SharedPackage {
	sandbox.environment(&command(argv)).shared
}

#[test]
fn code_of_the_worktree_is_told_for_what_imports_it() {
	let sandbox = editable();
	let expected = ImportedSource {
		label: ".venv".to_owned(),
		source: "src".into(),
	};
	assert_eq!(shared(&sandbox, &["pytest"]).imported_list(), [expected]);
	assert_eq!(
		shared(&sandbox, &["uv", "run", "pytest"]).imported_list(),
		[]
	);
	let mut typed = preset_command(&["ty"]);
	assert_eq!(sandbox.environment(&typed).shared.imported_list(), []);
	if let setting::Kind::Command(tool) = &mut typed.kind {
		tool.package_env = vec!["VIRTUAL_ENV".to_owned()];
	}
	assert_eq!(sandbox.environment(&typed).shared.imported_list().len(), 1);
	let test = of_kind(setting::Kind::Test(setting::TestRule::default()));
	assert_eq!(sandbox.environment(&test).shared.imported_list(), []);
}

#[test]
fn install_into_the_environment_of_the_worktree_is_refused() {
	let sandbox = Sandbox::new();
	drop(sandbox.python("work/one/.venv"));
	for argv in [
		["bash", "-c", "pip --quiet install -e . && pytest"].as_slice(),
		&["python", "-m", "pip", "install", "."],
		&["pip3.13", "install", "."],
		&["poetry", "install"],
		&["uv", "pip", "install", "-e", "."],
		&["uv", "--quiet", "pip", "install", "."],
	] {
		let told = shared(&sandbox, argv).installation().unwrap();
		assert!(told.ends_with("into .venv of the worktree"), "{told}");
	}
	for argv in [
		["pip", "list"].as_slice(),
		&["uv", "run", "pip", "install", "."],
		&["uvx", "pip", "install", "."],
	] {
		assert_eq!(shared(&sandbox, argv).installation(), None, "{argv:?}");
	}
	let mut far = Sandbox::new();
	far.set("VIRTUAL_ENV", far.python("far"));
	let told = shared(&far, &["pip", "install", "."])
		.installation()
		.unwrap();
	assert!(told.ends_with("/far"), "{told}");
}

#[test]
fn install_without_an_environment_is_refused_when_it_reaches_the_home() {
	let sandbox = Sandbox::new();
	for argv in [
		["pip", "install", "--user", "-e", "."].as_slice(),
		&["bash", "-c", "python3 setup.py develop && pytest"],
	] {
		assert_eq!(
			shared(&sandbox, argv).installation().as_deref(),
			Some("not judged: it installs the copy of the commit outside of an environment"),
			"{argv:?}"
		);
	}
	for argv in [
		["poetry", "install"].as_slice(),
		&["bash", "-c", "python3 -m venv own && own/bin/pip install ."],
		&["pip", "install", "--target=vendor", "."],
	] {
		assert_eq!(shared(&sandbox, argv).installation(), None, "{argv:?}");
	}
}

#[test]
fn install_that_reaches_no_shared_folder_is_judged() {
	let sandbox = Sandbox::new();
	let mut own = command(&["pip", "install", "--user", "."]);
	assert!(sandbox.environment(&own).shared.installation().is_some());
	drop(own.env_map.insert("HOME".to_owned(), "{tmp}".to_owned()));
	assert_eq!(sandbox.environment(&own).shared.installation(), None);
}

#[test]
fn changed_package_is_named_with_the_command_that_repairs_it() {
	let sandbox = editable();
	let shared = shared(&sandbox, &["make"]);
	let before = shared.state();
	assert_eq!(shared.change(&before), None);
	drop(sandbox.write(&format!("{SITE}/__pycache__/own.pyc"), ""));
	assert_eq!(shared.change(&before), None);
	drop(sandbox.write(&format!("{SITE}/own.pth"), "/snapshot/src"));
	let expected = PackageChange {
		help: "in the worktree: pip install -e .".to_owned(),
		message: "changed .venv from the copy of the commit: \
			lib/python3.13/site-packages/own.pth"
			.to_owned(),
	};
	assert_eq!(shared.change(&before), Some(expected));
	drop(sandbox.write("work/one/uv.lock", ""));
	assert_eq!(
		shared.change(&before).unwrap().help,
		"in the worktree: uv sync --reinstall"
	);
	fs::remove_file(sandbox.path(&format!("{SITE}/own.pth"))).unwrap();
	assert!(shared.change(&before).is_some());
}

#[test]
fn first_package_of_a_library_is_a_change() {
	let sandbox = Sandbox::new();
	drop(sandbox.write("work/one/uv.lock", ""));
	drop(sandbox.program("usr/bin/python3.13", "x"));
	drop(sandbox.link("bin/python3", sandbox.path("usr/bin/python3.13")));
	drop(sandbox.python("work/one/venv"));
	drop(sandbox.python("work/one/venv311"));
	for site in [
		USER_SITE,
		"usr/local/lib/python3.13/dist-packages",
		"work/one/venv/lib/python3.13/site-packages",
	] {
		let shared = shared(&sandbox, &["make"]);
		let before = shared.state();
		drop(sandbox.write(&format!("{site}/own.pth"), "/snapshot/src"));
		assert!(shared.change(&before).is_some(), "{site}");
	}
	fs::remove_dir_all(sandbox.path("home/.local")).unwrap();
	drop(sandbox.python("work/one/.venv"));
	let shared = shared(&sandbox, &["uv", "pip", "check"]);
	let before = shared.state();
	drop(sandbox.write(&format!("{USER_SITE}/own.pth"), "/snapshot/src"));
	assert_eq!(
		shared.change(&before).unwrap().help,
		"in the worktree: pip install -e ."
	);
	let source = sandbox.root.to_str().unwrap().to_owned();
	drop(sandbox.write(&format!("{USER_SITE}/own.pth"), &source));
	assert_eq!(
		sandbox
			.environment(&command(&["make"]))
			.shared
			.imported_list(),
		[]
	);
}
