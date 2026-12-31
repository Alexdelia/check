use setting::Check;

use crate::test_support::{Sandbox, command};

fn withheld_list(name_list: &[&str], text: &str) -> Vec<String> {
	let mut sandbox = Sandbox::new();
	for name in name_list {
		sandbox.set(*name, "x");
	}
	let check = Check {
		pass_env_list: vec!["PASSED_*".to_owned()],
		..command(&["tool"])
	};
	sandbox.environment(&check).withheld_list(text)
}

#[test]
fn whole_word_of_a_variable_that_is_not_given_is_told() {
	assert_eq!(
		withheld_list(
			&["DATABASE_URL", "PASSED_URL"],
			"error: $DATABASE_URL, PASSED_URL and OTHER_URL are not set"
		),
		["DATABASE_URL"]
	);
	assert_eq!(
		withheld_list(&["DATABASE_URL"], "MY_DATABASE_URL DATABASE_URL2"),
		Vec::<String>::new()
	);
}

#[test]
fn at_most_3_are_told_in_order() {
	assert_eq!(
		withheld_list(
			&["DDDD", "CCCC", "AAAA", "BBBB"],
			"DDDD CCCC BBBB BBBB AAAA"
		),
		["AAAA", "BBBB", "CCCC"]
	);
}

#[test]
fn session_short_and_barred_names_are_not_told() {
	let name_list = [
		"HOME",
		"PATH",
		"USER",
		"PWD",
		"OLDPWD",
		"SHELL",
		"SHLVL",
		"TERM",
		"LANG",
		"LC_ALL",
		"XDG_RUNTIME_DIR",
		"SSH_AUTH_SOCK",
		"TMPDIR",
		"ABC",
		"version",
		"GIT_DIR",
		"CARGO_TARGET_DIR",
	];
	assert_eq!(
		withheld_list(&name_list, &name_list.join(" ")),
		Vec::<String>::new()
	);
}

#[test]
fn variable_of_the_desktop_that_a_failure_names_is_told() {
	for name in [
		"DBUS_SESSION_BUS_ADDRESS",
		"DISPLAY",
		"WAYLAND_DISPLAY",
		"XAUTHORITY",
	] {
		assert_eq!(
			withheld_list(&[name], &format!("error: {name} is not set")),
			[name]
		);
	}
}
