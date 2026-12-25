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
