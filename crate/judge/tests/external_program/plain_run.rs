use std::fs;

use verdict::JudgeEnd;

use crate::project::{Project, failed_list, file};

const LOCK: &str = "Cargo.lock";
const SETTING_LIST: [Setting; 10] = [
	Setting {
		config: ("biome.json", "{ \"linter\": { \"fix\": true } }\n"),
		content: "debugger\nlet a  =   1\n",
		name: "a.js",
		preset: "biome",
	},
	Setting {
		config: ("biome.json", "{}\n"),
		content: "debugger\nlet a  =   1\n",
		name: "a.js",
		preset: "biome",
	},
	Setting {
		config: (".deadnix.toml", "edit = true\n"),
		content: "let unused = 1; in { }\n",
		name: "a.nix",
		preset: "deadnix",
	},
	Setting {
		config: ("ruff.toml", "fix = true\nunsafe-fixes = true\n"),
		content: "import os\n",
		name: "a.py",
		preset: "ruff",
	},
	Setting {
		config: ("pyproject.toml", "[tool.ruff]\nfix-only = true\n"),
		content: "import os\n",
		name: "a.py",
		preset: "ruff",
	},
	Setting {
		config: (".shellcheckrc", "enable=all\n"),
		content: "#!/bin/sh\necho $1\n",
		name: "a.sh",
		preset: "shellcheck",
	},
	Setting {
		config: ("statix.toml", "fix = true\n"),
		content: "{ a = if true == true then 1 else 2; }\n",
		name: "a.nix",
		preset: "statix",
	},
	Setting {
		config: ("tombi.toml", "[lint]\nfix = true\n"),
		content: "a = 1\na = 2\n",
		name: "a.toml",
		preset: "tombi",
	},
	Setting {
		config: ("typos.toml", "[default]\nwrite-changes = true\n"),
		content: "this is teh end\n",
		name: "a.md",
		preset: "typos",
	},
	Setting {
		config: (".yamllint", "extends: default\nfix: true\n"),
		content: "a:   1\n",
		name: "a.yaml",
		preset: "yamllint",
	},
];

struct Setting {
	config: (&'static str, &'static str),
	content: &'static str,
	name: &'static str,
	preset: &'static str,
}

fn package(name: &str, dependency: &str) -> String {
	format!(
		"[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{dependency}"
	)
}

#[test]
fn setting_of_the_project_never_makes_a_check_repair() {
	for setting in SETTING_LIST {
		let Setting {
			config: (config, text),
			content,
			name,
			preset,
		} = setting;
		let project = Project::new(&format!("preset = [\"{preset}\"]\n"));
		project.write(config, text);
		project.write(name, content);
		let judgment = project.judge(&[name.as_bytes()]);
		assert!(!judgment.passed(), "{preset} {judgment:#?}");
		assert_eq!(project.text(name), content, "{preset} with {text}");
		assert_eq!(fs::read_dir(project.root()).unwrap().count(), 2, "{preset}");
	}
}

#[test]
fn ruff_repairs_only_when_asked() {
	let project = Project::new("preset = [\"ruff\"]\n");
	project.write("ruff.toml", "fix = true\nfix-only = true\n");
	project.write("a.py", "import os\n");
	let judgment = project.judge(&[b"a.py"]);
	assert_eq!(judgment.end, JudgeEnd::Judged, "{judgment:#?}");
	assert_eq!(failed_list(&judgment), [file(b"a.py")]);
	assert_eq!(project.text("a.py"), "import os\n");
	drop(project.repair(&[b"a.py"]));
	assert_eq!(project.text("a.py"), "");
}

#[test]
fn outdated_never_writes_the_lock_file() {
	let project = Project::new("preset = [\"outdated\"]\n");
	project.write(
		"Cargo.toml",
		"[workspace]\nmembers = [\"part/*\"]\nresolver = \"3\"\n",
	);
	let both = "beside = { path = \"../../../beside\" }\ntwo = { path = \"../two\" }\n";
	for (folder, name, dependency) in [
		("part/one", "one", both),
		("part/two", "two", ""),
		("../beside", "beside", ""),
	] {
		project.write(format!("{folder}/Cargo.toml"), &package(name, dependency));
		project.write(format!("{folder}/src/lib.rs"), "");
	}
	let judgment = project.judge_whole();
	assert!(judgment.passed(), "{judgment:#?}");
	assert!(!project.root().join(LOCK).exists());

	let stale = "version = 4\n\n[[package]]\nname = \"one\"\nversion = \"0.1.0\"\n";
	project.write(LOCK, stale);
	let repeated = project.judge_whole();
	assert!(repeated.passed(), "{repeated:#?}");
	assert_eq!(project.text(LOCK), stale);
}
