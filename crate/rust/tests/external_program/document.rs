use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use crate::plain::judged_like_plain;
use crate::program::program_on_path;
use crate::sandbox::Sandbox;

const DATA: &str = "\tlet text = std::fs::read_to_string(\"setting.toml\").unwrap();\n\tlet value: Vec<&str> = text.lines().map(|line| line.split('\"').nth(1).unwrap()).collect();\n\tlet path = std::path::Path::new(value[0]).join(value[1]);\n";
const LINK: &str = "\tlet text = std::fs::read_to_string(\"README.md\").unwrap();\n\tlet path = text.split(['(', ')']).nth(1).unwrap();\n";
const MANIFEST: &str = "\tlet text = std::fs::read_to_string(\"Cargo.toml\").unwrap();\n\tlet path = text.lines().find_map(|line| line.strip_prefix(\"page = \")).unwrap().trim_matches('\"');\n";
const README: &str = "\tlet path = env!(\"CARGO_PKG_README\");\n";
const ROOT: &str = "\tlet root = std::env::var_os(\"NEXTEST_WORKSPACE_ROOT\").unwrap();\n\tlet path = std::path::PathBuf::from(root).join(format!(\"doc/{name}.md\", name = \"guide\"));\n";
const SCRIPT: &str = "#[test]\nfn page() {\n\tassert!(std::process::Command::new(\"./script/verify\").status().unwrap().success());\n}\n";
const UNCOMPILED: &str = "#[test]\nfn page() {\n\tlet program = std::path::Path::new(env!(\"CARGO_TARGET_TMPDIR\")).join(\"pass\");\n\tlet built = std::process::Command::new(\"rustc\").arg(\"tests/ui/pass.rs\").arg(\"-o\").arg(&program).status();\n\tassert!(built.unwrap().success());\n\tassert!(std::process::Command::new(program).status().unwrap().success());\n}\n";

fn reading(path: &str) -> String {
	format!(
		"#[test]\nfn page() {{\n{path}\tassert_eq!(std::fs::read_to_string(path).unwrap(), \"good\");\n}}\n"
	)
}

fn with_member_list(name_list: &[&str]) -> Sandbox {
	let sandbox = Sandbox::without_coverage();
	let member_list: Vec<String> = name_list.iter().map(|name| format!("{name:?}, ")).collect();
	sandbox.replace(
		"Cargo.toml",
		"members = [",
		&format!("members = [{}", member_list.concat()),
	);
	for name in name_list {
		sandbox.write(&format!("{name}/src/lib.rs"), "");
		sandbox.write(
			&format!("{name}/Cargo.toml"),
			&format!(
				"[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\nreadme = \"../doc/guide.md\"\n\n[package.metadata]\npage = \"../doc/guide.md\"\n"
			),
		);
	}
	sandbox.write("doc/guide.md", "good");
	sandbox.lock();
	sandbox
}

#[test]
fn document_reaches_every_test_whatever_leads_to_it() {
	let row_list = [
		("data", reading(DATA)),
		("link", reading(LINK)),
		("manifest", reading(MANIFEST)),
		("readme", reading(README)),
		("root", reading(ROOT)),
		("script", SCRIPT.to_owned()),
		("uncompiled", UNCOMPILED.to_owned()),
	];
	let sandbox = with_member_list(&row_list.each_ref().map(|row| row.0));
	for (name, text) in &row_list {
		sandbox.write(&format!("{name}/tests/page.rs"), text);
	}
	sandbox.write(
		"data/setting.toml",
		"root = \"..\"\nfile = \"doc/guide.md\"\n",
	);
	sandbox.write("link/README.md", "[guide](../doc/guide.md)");
	sandbox.write(
		"script/script/verify",
		&format!(
			"#!{bash}\ncd ..\n[ \"$(<doc/guide.md)\" = good ]\n",
			bash = program_on_path("bash").display()
		),
	);
	fs::set_permissions(
		sandbox.root().join("script/script/verify"),
		fs::Permissions::from_mode(0o755),
	)
	.unwrap();
	sandbox.write(
		"uncompiled/tests/ui/pass.rs",
		"fn main() {\n\tassert_eq!(include_str!(\"../../../doc/guide.md\"), \"good\");\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write("doc/guide.md", "bad");
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 7);
}
