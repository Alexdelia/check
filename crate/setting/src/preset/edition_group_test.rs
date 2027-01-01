use crate::preset::test_support::Request;

fn package(edition: &str) -> String {
	format!("[package]\nname = \"x\"\nedition = \"{edition}\"\n")
}

fn edition_of(argv: &[String]) -> &str {
	argv.iter()
		.skip_while(|text| *text != "--edition")
		.nth(1)
		.unwrap()
}

fn group_list(request: &Request) -> Vec<String> {
	let format = request.format("rustfmt");
	let mut found = vec![format!(". {edition}", edition = edition_of(&format.argv))];
	found.extend(format.argv_group_list.iter().map(|group| {
		format!(
			"{path} {edition}",
			edition = edition_of(&group.argv),
			path = group.directory.display()
		)
	}));
	assert_eq!(
		edition_of(&format.list_argv.unwrap()),
		edition_of(&format.argv)
	);
	found
}

#[test]
fn package_of_another_edition_gets_its_own_command() {
	let request = Request::default()
		.file(
			"Cargo.toml",
			"[workspace]\nmembers = [\"crate/*\"]\n[workspace.package]\nedition = \"2024\"\n",
		)
		.file(
			"crate/a/Cargo.toml",
			"[package]\nname = \"a\"\nedition.workspace = true\n",
		)
		.file("crate/old/Cargo.toml", &package("2018"))
		.file("crate/old/inner/Cargo.toml", &package("2018"))
		.file("crate/old/new/Cargo.toml", &package("2024"))
		.file("crate/none/Cargo.toml", "[package]\nname = \"n\"\n")
		.listed();
	assert_eq!(
		group_list(&request),
		[
			". 2024",
			"crate/none 2015",
			"crate/old 2018",
			"crate/old/new 2024"
		]
	);
}

#[test]
fn package_named_by_the_root_is_found_without_a_listing() {
	let request = Request::default()
		.file(
			"Cargo.toml",
			"[workspace]\nmembers = [\"crate/old\"]\n[package]\nname = \"a\"\nedition = \"2024\"\n",
		)
		.file("crate/old/Cargo.toml", &package("2021"));
	assert_eq!(group_list(&request), [". 2024", "crate/old 2021"]);
}

#[test]
fn given_edition_is_used_everywhere() {
	let request = Request::default()
		.option("edition", "2021")
		.file("Cargo.toml", &package("2024"))
		.file("crate/old/Cargo.toml", &package("2018"))
		.listed();
	assert_eq!(group_list(&request), [". 2021"]);
}

#[test]
fn nested_manifest_that_does_not_parse_is_left_alone() {
	let request = Request::default()
		.file("Cargo.toml", &package("2024"))
		.file("fixture/broken/Cargo.toml", "[package\n")
		.file(
			"fixture/lost/Cargo.toml",
			"[package]\nname = \"a\"\nedition.workspace = true\n",
		)
		.listed();
	assert_eq!(group_list(&request), [". 2024"]);
}

#[test]
fn file_another_package_names_has_the_newest_edition() {
	let request = Request::default()
		.file("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n")
		.file("a/Cargo.toml", &package("2018"))
		.file("a/src/lib.rs", "mod shared;")
		.file("a/src/shared.rs", "")
		.file("b/Cargo.toml", &package("2024"))
		.file(
			"b/src/lib.rs",
			"#[path = \"../../a/src/shared.rs\"] mod shared;",
		)
		.listed();
	assert_eq!(
		group_list(&request),
		[". 2024", "a 2018", "a/src/shared.rs 2024"]
	);
	assert_eq!(group_list(&request.option("edition", "2021")), [". 2021"]);
}

#[test]
fn rustfmt_is_asked_about_a_file_when_a_config_can_leave_it_out() {
	let request = Request::default()
		.file("Cargo.toml", &package("2024"))
		.file("old/Cargo.toml", &package("2018"))
		.listed();
	let asked = |wanted: &Request| {
		let format = wanted.format("rustfmt");
		let group = format.argv_group_list.first().unwrap().clone();
		(format.ask_argv, group.ask_argv)
	};
	assert_eq!(asked(&request), (None, None));
	let plain = request.clone().file("rustfmt.toml", "max_width = 80\n");
	assert_eq!(asked(&plain), (None, None));
	for (path, text) in [
		("rustfmt.toml", "ignore = [\"a.rs\"]\n"),
		("old/.rustfmt.toml", "format_generated_files = false\n"),
	] {
		let (whole, group) = asked(&request.clone().file(path, text));
		assert_eq!(edition_of(&whole.unwrap()), "2024");
		assert_eq!(edition_of(&group.clone().unwrap()), "2018");
		assert!(group.unwrap().contains(&"skip_children=true".to_owned()));
	}
}
