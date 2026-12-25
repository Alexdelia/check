use crate::test_support::translated_hook::translated_entry;

const RUST: &[(&str, &str)] = &[
	(
		"Cargo.toml",
		"[package]\nname = \"a\"\nedition = \"2024\"\n",
	),
	("dx/deny.toml", ""),
	("dx/nextest.toml", ""),
	("src/lib.rs", ""),
];
const RUST_PROGRAM: &[&str] = &[
	"cargo",
	"cargo-clippy",
	"cargo-deny",
	"cargo-llvm-cov",
	"cargo-nextest",
	"clippy-driver",
	"git",
	"rustc",
	"rustdoc",
	"rustfmt",
];

#[test]
fn a_command_line_becomes_the_keys_of_its_preset() {
	for (entry, wanted) in [
		(
			"cargo clippy --all-targets -- --deny warnings",
			"[check.clippy]\nstage = \"commit\"\n",
		),
		(
			"cargo clippy -- -D warnings -W clippy::pedantic",
			"[check.clippy]\nlint = [\"-W\", \"clippy::pedantic\"]\n",
		),
		(
			"cargo clippy --all-features",
			"[check.clippy]\nargument = [\"--workspace\", \"--all-features\"]\n",
		),
		(
			"cargo clippy -p a",
			"[check.clippy]\nargument = [\"-p\", \"a\"]\n",
		),
		(
			"cargo nextest run --config-file dx/nextest.toml --profile=slow",
			"[check.test]\nconfig = \"dx/nextest.toml\"\nprofile = \"slow\"\n",
		),
		(
			"env NEXTEST_PROFILE=slow cargo nextest run",
			"config = \"dx/nextest.toml\"\nprofile = \"slow\"\n",
		),
		(
			"cargo llvm-cov nextest --fail-under-lines 90 --fail-under-functions 100",
			"config = \"dx/nextest.toml\"\nline = 90\nregion = 0\n",
		),
		(
			"cargo deny check --config dx/deny.toml",
			"[check.advisory]\nconfig = \"dx/deny.toml\"\n",
		),
		("cargo test --doc", "[check.doctest]\nstage = \"commit\"\n"),
		(
			"cargo doc --no-deps",
			"[check.rustdoc]\nstage = \"commit\"\n",
		),
		("rustfmt --edition 2024 --check", "\"rustfmt\""),
		(
			"rustfmt --edition 2021 --check",
			"[check.rustfmt]\nedition = \"2021\"\n",
		),
	] {
		let found = translated_entry(entry, RUST, RUST_PROGRAM);
		assert!(found.text.contains(wanted), "{entry}: {found:?}");
		assert_eq!(found.note_list, Vec::<String>::new(), "{entry}");
	}
}

#[test]
fn coverage_that_runs_the_tests_replaces_them() {
	let found = translated_entry("cargo llvm-cov nextest", RUST, RUST_PROGRAM);
	assert!(found.text.contains("[check.coverage]"), "{found:?}");
	assert!(!found.text.contains("\"test\""), "{found:?}");
}

#[test]
fn a_flake_attribute_is_kept() {
	let flake = [("flake.nix", "{ }\n")];
	let found = translated_entry("nix build .#default .#other -L", &flake, &["git", "nix"]);
	assert!(
		found
			.text
			.contains("[check.nix-build]\nattribute = [\"default\", \"other\"]\n"),
		"{found:?}"
	);
}

#[test]
fn what_a_preset_cannot_say_is_left_out_with_its_cause() {
	for (entry, cause) in [
		("typos --config", "--config has no value"),
		("typos --config gone.toml", "gone.toml"),
		("cargo nextest run --profile", "--profile has no value"),
		("env RUSTFLAGS=x cargo clippy", "its variable RUSTFLAGS"),
		(
			"typos --file /nix/store/00000000000000000000000000000000-a",
			"only in the nix store",
		),
	] {
		let found = translated_entry(entry, RUST, &["cargo", "cargo-nextest", "typos"]);
		assert!(
			found
				.note_list
				.iter()
				.any(|note| note.starts_with("hook: left out, ") && note.contains(cause)),
			"{entry}: {found:?}"
		);
	}
}

#[test]
fn a_wrapper_is_said_and_a_missing_program_too() {
	let wrapped = translated_entry("my-wrapper typos", &[("a.txt", "x\n")], &["typos"]);
	assert_eq!(
		wrapped.note_list,
		["my-wrapper: wrapper not kept, check runs the tool itself"]
	);
	let missing = translated_entry("typos --hidden", &[("a.txt", "x\n")], &[]);
	assert!(
		missing.missing_list.contains(&"typos".to_owned()),
		"{missing:?}"
	);
	assert!(!missing.text.contains("typos"), "{missing:?}");
}

#[test]
fn a_script_named_like_a_policy_is_replaced_and_said() {
	let file_list = [("script/no-comment.sh", ""), ("a.rs", "")];
	let found = translated_entry("script/no-comment.sh", &file_list, &[]);
	assert_eq!(found.stand_in_list, ["no-comment"]);
	assert!(found.text.contains("\"no-comment\""), "{found:?}");
}
