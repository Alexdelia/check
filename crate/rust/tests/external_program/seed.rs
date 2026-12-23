use std::fs;
use std::time::SystemTime;

use rust::seed_target;

use crate::program::run;
use crate::sandbox::Sandbox;

const FOREIGN_FILE_LIST: [(&str, &str); 3] = [
	(
		"Cargo.toml",
		"[package]\nname = \"foreign\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
	),
	(
		"build.rs",
		"use std::{env, fs, path::Path};\n\nfn main() {\n\tlet path = Path::new(&env::var_os(\"OUT_DIR\").unwrap()).join(\"made.rs\");\n\tfs::write(path, \"pub const MADE: u32 = 4;\").unwrap();\n\tprintln!(\"cargo:rerun-if-changed=build.rs\");\n}\n",
	),
	(
		"src/lib.rs",
		"include!(concat!(env!(\"OUT_DIR\"), \"/made.rs\"));\n",
	),
];

fn with_foreign_package() -> Sandbox {
	let mut sandbox = Sandbox::new();
	sandbox.coverage = None;
	let foreign = sandbox.path("foreign");
	fs::create_dir_all(foreign.join("src")).unwrap();
	for (name, content) in FOREIGN_FILE_LIST {
		fs::write(foreign.join(name), content).unwrap();
	}
	let env_list = sandbox.env_list();
	let command_list: [&[&str]; 3] = [
		&["init", "--quiet", "--initial-branch=main"],
		&["add", "--all"],
		&[
			"-c",
			"user.name=test",
			"-c",
			"user.email=test@example.com",
			"commit",
			"--quiet",
			"--message=first",
		],
	];
	for argument_list in command_list {
		drop(run("git", argument_list, &foreign, &env_list));
	}
	sandbox.replace(
		"tool/Cargo.toml",
		"[dependencies]\n",
		&format!(
			"[dependencies]\nforeign = {{ git = \"file://{}\" }}\n",
			foreign.display()
		),
	);
	sandbox.replace(
		"tool/src/main.rs",
		"part::double(4)",
		"part::double(foreign::MADE)",
	);
	drop(run(
		"cargo",
		&["generate-lockfile"],
		&sandbox.root(),
		&env_list,
	));
	sandbox
}

#[test]
fn seeded_target_builds_only_the_members_and_never_an_old_one() {
	let mut sandbox = with_foreign_package();
	assert!(
		sandbox
			.passed()
			.report()
			.text
			.starts_with("built (3): foreign, part, tool\n")
	);
	let target = sandbox.path("target");
	let report = seed_target(
		&target,
		&sandbox.path("next-target"),
		&["part".to_owned(), "tool".to_owned()],
	)
	.unwrap()
	.unwrap();
	assert_eq!((report.package, report.unit), (1, 3));
	sandbox.replace("tool/src/main.rs", "foreign::MADE", "foreign::MADE + 1");
	sandbox.replace("tool/tests/run.rs", "\"8\\n\"", "\"10\\n\"");
	for name in ["tool/src/main.rs", "tool/tests/run.rs"] {
		sandbox.touch(name, SystemTime::UNIX_EPOCH);
	}
	fs::remove_dir_all(&target).unwrap();
	sandbox.target = "next-target";
	assert!(
		sandbox
			.passed()
			.report()
			.text
			.starts_with("built (2): part, tool\n")
	);
}
