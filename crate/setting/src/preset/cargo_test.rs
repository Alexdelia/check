use crate::ToolCommand;
use crate::preset::test_support::Request;

fn argv_text(command: &ToolCommand) -> String {
	let fix = command.fix.as_ref().map_or_default(|argv| argv.join(" "));
	format!(
		"{argv}\n  variant {variant:?}\n  fix {fix}",
		argv = command.argv.join(" "),
		variant = command.variant_list
	)
}

#[test]
fn clippy_reports_every_crate_and_every_target() {
	insta::assert_snapshot!(
		[
			Request::default(),
			Request::default().argument(&["--package", "a", "--lib"]),
			Request::default().argument(&["--workspace", "--all-targets"]),
			Request::default().argument(&["--example=a"]),
			Request::default().option("lint", vec!["--deny", "clippy::todo"]),
		]
		.map(|request| argv_text(&request.command("clippy")))
		.join("\n")
	);
}

#[test]
fn configuration_of_a_cargo_command_is_what_it_reads() {
	let name_list = |name: &str| Request::default().command(name).config_name_list;
	for name in [
		"advisory", "clippy", "deny", "doctest", "outdated", "rustdoc",
	] {
		let found = name_list(name);

		for path in [".cargo/config.toml", "rust-toolchain.toml"] {
			assert!(found.contains(&path.to_owned()), "{name} {path}");
		}
		assert_eq!(found.contains(&"clippy.toml".to_owned()), name == "clippy");
	}
}
