use setting::{Check, Kind};

use crate::test_support::{Sandbox, command};

fn check() -> Check {
	let mut check = command(&["tool"]);
	if let Kind::Command(tool) = &mut check.kind {
		tool.package_env = vec!["PYTHONPATH".to_owned(), "VIRTUAL_ENV".to_owned()];
	}
	check.pass_env_list = tool_env();
	check
}

fn tool_env() -> Vec<String> {
	["OTHER", "PYTHONPATH", "VIRTUAL_ENV"]
		.map(str::to_owned)
		.to_vec()
}

fn found(change: impl FnOnce(&mut Sandbox)) -> Option<String> {
	let mut sandbox = Sandbox::new();
	change(&mut sandbox);
	sandbox
		.environment(&check())
		.uncompared
		.map(|text| text.split(' ').next().unwrap().to_owned())
}

#[test]
fn folder_of_packages_outside_of_the_store_is_told() {
	for value in ["/venv", "lib", ":/venv", "/nix/store/../venv"] {
		assert_eq!(
			found(|sandbox| sandbox.set("VIRTUAL_ENV", value)).as_deref(),
			Some("VIRTUAL_ENV"),
			"{value}"
		);
	}
	let second = found(|sandbox| {
		let inside = sandbox.path("nix/store/a");
		sandbox.set(
			"PYTHONPATH",
			format!("{inside}:/b", inside = inside.display()),
		);
	});
	assert_eq!(second.as_deref(), Some("PYTHONPATH"));
}

#[test]
fn folder_of_packages_in_the_store_holds() {
	let inside = found(|sandbox| {
		let store = sandbox.path("nix/store");
		sandbox.set(
			"PYTHONPATH",
			format!("{store}/a/lib::{store}/b", store = store.display()),
		);
		sandbox.set("VIRTUAL_ENV", "");
		sandbox.set("OTHER", "/venv");
	});
	assert_eq!(inside, None);
}
