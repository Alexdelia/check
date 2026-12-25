use std::fs;
use std::path::PathBuf;

use crate::test_support::bench::Bench;
use crate::test_support::outcome::ready;

const LIBRARY: &str = "../library/src/lib.rs";
const MANIFEST: &str =
	"[package]\nname = \"a\"\n[dependencies]\nlibrary = { path = \"../library\" }\n";
const PRESET_LIST: [&str; 4] = ["clippy", "doctest", "rustdoc", "test"];

fn dependent(preset: &str) -> Bench {
	Bench::new(
		&format!("[check.{preset}]\n"),
		&[
			("Cargo.toml", MANIFEST),
			("src/lib.rs", ""),
			("../library/Cargo.toml", "[package]\nname = \"library\"\n"),
			(LIBRARY, ""),
		],
	)
}

#[test]
fn package_beside_the_repository_counts_by_its_content() {
	for preset in PRESET_LIST {
		let bench = dependent(preset);
		bench.pass();
		assert_eq!(bench.outcome(), [format!("{preset} passed 1")]);
		for name in ["../library/target/debug/x", "../library/.git/index"] {
			bench.disk.write(name, "made");
		}
		bench.pass();
		bench.disk.write("../library/target/debug/x", "made again");
		assert_eq!(bench.outcome(), [format!("{preset} passed 1")]);
		bench.disk.write(LIBRARY, "fn new() {}");
		assert!(
			bench.outcome()[0].starts_with(&format!("{preset} run ")),
			"{outcome:?}",
			outcome = bench.outcome()
		);
	}
}

#[test]
fn package_too_large_to_read_is_named() {
	let bench = dependent("clippy");
	assert_eq!(ready(&bench.plan(), "clippy").unkeyed, None);
	for number in 0_i32..5000_i32 {
		fs::write(bench.disk.path(&format!("../library/{number}")), "").unwrap();
	}
	assert_eq!(
		ready(&bench.plan(), "clippy").unkeyed,
		Some(PathBuf::from("../library"))
	);
}

#[test]
fn workspace_of_a_package_outside_counts_by_its_content() {
	for preset in PRESET_LIST {
		let bench = dependent(preset);
		bench.disk.write(
			"../Cargo.toml",
			"[workspace]\n[workspace.package]\nedition = \"2021\"\n",
		);
		bench.pass();
		assert_eq!(bench.outcome(), [format!("{preset} passed 1")]);
		bench.disk.write(
			"../Cargo.toml",
			"[workspace]\n[workspace.package]\nedition = \"2024\"\n",
		);
		assert!(bench.outcome()[0].starts_with(&format!("{preset} run ")));
	}
}
