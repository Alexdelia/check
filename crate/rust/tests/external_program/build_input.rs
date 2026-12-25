use std::fs;

use crate::plain::judged_like_plain;
use crate::sandbox::Sandbox;

const NONE: [&str; 0] = [];

fn with_build_script(script: &str) -> Sandbox {
	let sandbox = Sandbox::without_coverage();
	sandbox.write("part/build.rs", script);
	sandbox.write("part/number/one.txt", "1");
	sandbox.write("part/number/two.txt", "2");
	sandbox.write(
		"part/tests/built.rs",
		"#[test]\nfn built() {\n\tassert_eq!(env!(\"NUMBER\"), \"2\");\n}\n",
	);
	sandbox
}

fn package(name: &str, rest: &str) -> String {
	format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n{rest}")
}

fn with_package(name: &str, manifest: &str, source: &str, dependency: &str) -> Sandbox {
	let sandbox = Sandbox::without_coverage();
	sandbox.replace("Cargo.toml", "\"part\"", &format!("\"{name}\", \"part\""));
	sandbox.write(&format!("{name}/Cargo.toml"), &package(name, manifest));
	sandbox.write(&format!("{name}/src/lib.rs"), source);
	sandbox.write("part/Cargo.toml", &package("part", dependency));
	sandbox.lock();
	sandbox
}

#[test]
fn changed_build_script_runs_what_it_builds() {
	let sandbox =
		with_build_script("fn main() {\n\tprintln!(\"cargo::rustc-env=NUMBER={}\", 1 + 1);\n}\n");
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("part/build.rs", "1 + 1", "1 + 2");
	let changed = judged_like_plain(&sandbox);
	assert!(!changed.report().passed);
	assert!(changed.run_list().contains(&"part::built"));
}

#[test]
fn file_deleted_under_a_build_script_that_names_no_input_is_noticed() {
	let sandbox = with_build_script(
		"fn main() {\n\tlet count = std::fs::read_dir(\"number\").unwrap().count();\n\tprintln!(\"cargo::rustc-env=NUMBER={count}\");\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	fs::remove_file(sandbox.root().join("part/number/one.txt")).unwrap();
	assert!(!judged_like_plain(&sandbox).report().passed);
}

#[test]
fn file_a_build_script_reads_is_noticed_behind_an_old_time() {
	let sandbox = with_build_script(
		"fn main() {\n\tprintln!(\"cargo::rerun-if-changed=number/two.txt\");\n\tlet number = std::fs::read_to_string(\"number/two.txt\").unwrap();\n\tprintln!(\"cargo::rustc-env=NUMBER={number}\");\n}\n",
	);
	sandbox.touch_old("part/number/two.txt");
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/number/two.txt", "3");
	sandbox.touch_old("part/number/two.txt");
	assert!(!judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/number/two.txt", "2");
	sandbox.touch_old("part/number/two.txt");
	assert!(judged_like_plain(&sandbox).report().passed);
}

#[test]
fn included_text_is_part_of_the_code() {
	let sandbox = Sandbox::without_coverage();
	sandbox.write("part/src/word.txt", "one");
	sandbox.replace(
		"part/src/part_test.rs",
		"use std::fs;\n",
		"use std::fs;\n\n#[test]\nfn word() {\n\tassert_eq!(include_str!(\"word.txt\").len(), 3);\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/src/word.txt", "three");
	assert!(!judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/src/word.txt", "two");
	assert!(judged_like_plain(&sandbox).report().passed);
}

#[test]
fn feature_turned_on_in_the_manifest_is_noticed() {
	let sandbox = Sandbox::without_coverage();
	sandbox.write(
		"part/Cargo.toml",
		&package("part", "[features]\ndefault = []\nwrong = []\n"),
	);
	sandbox.replace(
		"part/src/lib.rs",
		"\tnumber * 2\n",
		"\tif cfg!(feature = \"wrong\") { 7 } else { number * 2 }\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("part/Cargo.toml", "default = []", "default = [\"wrong\"]");
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 2);
	sandbox.replace("part/Cargo.toml", "default = [\"wrong\"]", "default = []");
	assert!(judged_like_plain(&sandbox).report().passed);
}

#[test]
fn changed_development_dependency_runs_its_users() {
	let sandbox = with_package(
		"kit",
		"",
		"pub fn expected() -> u32 {\n\t4\n}\n",
		"[dev-dependencies]\nkit = { path = \"../kit\" }\n",
	);
	sandbox.replace(
		"part/src/part_test.rs",
		"half(8), 4",
		"half(8), kit::expected()",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("kit/src/lib.rs", "\t4\n", "\t5\n");
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 1);
	assert_eq!(changed.run_list(), ["kit", "part"]);
}

#[test]
fn changed_macro_runs_what_it_writes() {
	let sandbox = with_package(
		"mark",
		"[lib]\nproc-macro = true\n",
		"use proc_macro::TokenStream;\n\n#[proc_macro]\npub fn four(_: TokenStream) -> TokenStream {\n\t\"4_u32\".parse().unwrap()\n}\n",
		"[dependencies]\nmark = { path = \"../mark\" }\n",
	);
	sandbox.replace(
		"part/src/part_test.rs",
		"half(8), 4",
		"half(8), mark::four!()",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("mark/src/lib.rs", "\"4_u32\"", "\"5_u32\"");
	assert!(!judged_like_plain(&sandbox).report().passed);
	sandbox.replace("mark/src/lib.rs", "\"5_u32\"", "\"4_u32\"");
	let back = judged_like_plain(&sandbox);
	assert!(back.report().passed);
	assert_eq!(back.run_list(), NONE);
}
