use crate::preset::test_support::Request;

const INHERITED: &str = "[package]\nedition.workspace = true\n";
const VIRTUAL: &str = "[workspace]\nmembers = [\"crate/*\"]\n";
const WORKSPACE: &str = "[workspace.package]\nedition = \"2024\"\n";

fn edition(request: &Request) -> Option<String> {
	let argv = request.format("rustfmt").argv;
	argv.into_iter()
		.skip_while(|argument| argument != "--edition")
		.nth(1)
}

fn package(edition: &str) -> String {
	format!("[package]\nedition = \"{edition}\"\n")
}

fn refusal(request: &Request) -> String {
	request.build("rustfmt").unwrap_err()
}

#[test]
fn option_wins_over_the_manifest() {
	let request = Request::default().file("Cargo.toml", WORKSPACE);

	assert_eq!(edition(&request).as_deref(), Some("2024"));
	assert_eq!(
		edition(&request.option("edition", "2021")).as_deref(),
		Some("2021")
	);
}

#[test]
fn edition_of_the_root_package_wins_over_the_one_it_offers_to_others() {
	let manifest = format!("{WORKSPACE}{package}", package = package("2018"));

	assert_eq!(
		edition(&Request::default().file("Cargo.toml", &manifest)).as_deref(),
		Some("2018")
	);
	assert_eq!(
		edition(&Request::default().file("Cargo.toml", &package("2018"))).as_deref(),
		Some("2018")
	);
}

#[test]
fn nearest_manifest_wins() {
	let request = Request::default()
		.directory("tool/app")
		.file("Cargo.toml", &package("2018"))
		.file("tool/Cargo.toml", &package("2021"));

	assert_eq!(edition(&request).as_deref(), Some("2021"));
}

#[test]
fn inherited_edition_is_read_from_the_workspace_above() {
	let request = Request::default()
		.directory("crate/group/app")
		.file("Cargo.toml", WORKSPACE)
		.file("crate/Cargo.toml", &package("2018"))
		.file("crate/group/app/Cargo.toml", INHERITED);

	assert_eq!(edition(&request).as_deref(), Some("2024"));
}

#[test]
fn package_without_edition_has_the_one_cargo_gives_it() {
	let request = Request::default().file("Cargo.toml", "[package]\nname = \"app\"\n");

	assert_eq!(edition(&request).as_deref(), Some("2015"));
}

#[test]
fn old_name_of_the_package_table_is_read_like_the_new_one() {
	let old = Request::default().file(
		"Cargo.toml",
		"[project]\nname = \"app\"\nedition = \"2021\"\n",
	);
	let silent = Request::default().file("Cargo.toml", "[project]\nname = \"app\"\n");
	let both = Request::default().file(
		"Cargo.toml",
		"[package]\nedition = \"2018\"\n[project]\nedition = \"2021\"\n",
	);

	assert_eq!(edition(&old).as_deref(), Some("2021"));
	assert_eq!(edition(&silent).as_deref(), Some("2015"));
	assert_eq!(edition(&both).as_deref(), Some("2018"));
}

#[test]
fn edition_nobody_names_is_asked_for() {
	let member = Request::default()
		.directory("crate/app")
		.file("crate/app/Cargo.toml", INHERITED);

	insta::assert_snapshot!(
		[
			refusal(&Request::default().file("Cargo.toml", VIRTUAL)),
			refusal(&member),
			refusal(&member.file("Cargo.toml", VIRTUAL)),
		]
		.join("\n"),
		@"
	key 'edition' is required: Cargo.toml names none, write one of 2015, 2018, 2021, 2024
	key 'edition' is required: crate/app/Cargo.toml names none, write one of 2015, 2018, 2021, 2024
	key 'edition' is required: crate/app/Cargo.toml names none, write one of 2015, 2018, 2021, 2024
	"
	);
}

#[test]
fn edition_may_come_from_the_formatter_configuration() {
	let request = Request::default().file("Cargo.toml", VIRTUAL);
	let named = "edition = \"2024\"\n";

	assert_eq!(edition(&request.clone().file("rustfmt.toml", named)), None);
	assert_eq!(
		edition(
			&request
				.clone()
				.config("dx/rustfmt.toml")
				.file("dx/rustfmt.toml", named)
		),
		None
	);
	assert!(
		refusal(&request.file("rustfmt.toml", "hard_tabs = true\n"))
			.starts_with("key 'edition' is required")
	);
}

#[test]
fn project_without_manifest_gets_no_edition() {
	assert_eq!(edition(&Request::default()), None);
}

#[test]
fn broken_manifest_above_is_named() {
	let request = Request::default()
		.directory("crate/app")
		.file("Cargo.toml", "[workspace\n")
		.file("crate/app/Cargo.toml", INHERITED);

	assert!(refusal(&request).starts_with("Cargo.toml:1: "));
}
