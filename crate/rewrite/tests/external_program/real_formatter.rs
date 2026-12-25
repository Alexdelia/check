use std::ffi::OsStr;

use rewrite::Applied;
use setting::Check;

use crate::program::program_on_path;
use crate::project::{Project, failed_list};

const TOOL_LIST: [Tool; 8] = [
	Tool {
		bad: "fn main() {\nlet a = [1,2];\n}\n",
		broken: "fn main() {\n",
		config: Some(("rustfmt.toml", "hard_tabs = true\n")),
		configured: "fn main() {\n\tlet a = [1, 2];\n}\n",
		good: "fn main() {\n    let a = [1, 2];\n}\n",
		name: "a b.rs",
		preset: "rustfmt",
		program: "rustfmt",
	},
	Tool {
		bad: "{a=1;}\n",
		broken: "{ a = \n",
		config: None,
		configured: "",
		good: "{ a = 1; }\n",
		name: "a b.nix",
		preset: "nixfmt",
		program: "nixfmt",
	},
	Tool {
		bad: "if true; then\n  echo a\nfi\n",
		broken: "if true; then\n",
		config: Some((
			".editorconfig",
			"[*]\nindent_style = space\nindent_size = 4\n",
		)),
		configured: "if true; then\n    echo a\nfi\n",
		good: "if true; then\n\techo a\nfi\n",
		name: "a b.sh",
		preset: "shfmt",
		program: "shfmt",
	},
	Tool {
		bad: "local a = {1,2}\nif a then\nb()\nend\n",
		broken: "local a = {\n",
		config: Some((
			"stylua.toml",
			"indent_type = \"Spaces\"\nindent_width = 2\n",
		)),
		configured: "local a = { 1, 2 }\nif a then\n  b()\nend\n",
		good: "local a = { 1, 2 }\nif a then\n\tb()\nend\n",
		name: "a b.lua",
		preset: "stylua",
		program: "stylua",
	},
	Tool {
		bad: "x = {'a':1}\n",
		broken: "x = {\n",
		config: Some(("ruff.toml", "[format]\nquote-style = \"single\"\n")),
		configured: "x = {'a': 1}\n",
		good: "x = {\"a\": 1}\n",
		name: "a b.py",
		preset: "ruff-format",
		program: "ruff",
	},
	Tool {
		bad: "a=[1,2]\n",
		broken: "a = [\n",
		config: Some((".taplo.toml", "[formatting]\ncompact_arrays = false\n")),
		configured: "a = [ 1, 2 ]\n",
		good: "a = [1, 2]\n",
		name: "a b.toml",
		preset: "taplo-format",
		program: "taplo",
	},
	Tool {
		bad: "const a = {b:1}\n",
		broken: "const a = {\n",
		config: Some((
			"biome.json",
			"{ \"javascript\": { \"formatter\": { \"semicolons\": \"asNeeded\" } } }\n",
		)),
		configured: "const a = { b: 1 }\n",
		good: "const a = { b: 1 };\n",
		name: "a b.js",
		preset: "biome-format",
		program: "biome",
	},
	Tool {
		bad: "a:   1\nb:\n    - 2\n",
		broken: "a: [\n",
		config: None,
		configured: "",
		good: "a: 1\nb:\n  - 2\n",
		name: "a b.yaml",
		preset: "yamlfmt",
		program: "yamlfmt",
	},
];

struct Tool {
	bad: &'static str,
	broken: &'static str,
	config: Option<(&'static str, &'static str)>,
	configured: &'static str,
	good: &'static str,
	name: &'static str,
	preset: &'static str,
	program: &'static str,
}

fn assert_encoding_refused(project: &Project, check: &Check, tool: &Tool) {
	let place = format!("sub/latin {name}", name = tool.name);
	project.write(&place, [tool.bad.as_bytes(), b"\xff\xfe\n"].concat());

	let rewrite = project.judge(check, &[OsStr::new(&place)]);

	assert_eq!(rewrite.judgment.failed_list.len(), 1);
	assert_eq!(rewrite.change_list, []);
}

fn assert_refused(project: &Project, check: &Check, tool: &Tool) {
	let broken = format!("sub/broken {name}", name = tool.name);
	let fine = format!("sub/fine {name}", name = tool.name);
	project.write(&broken, tool.broken);
	project.write(&fine, tool.good);

	let rewrite = project.judge(check, &[&broken, &fine].map(OsStr::new));

	assert_eq!(rewrite.change_list, []);
	assert_eq!(rewrite.judgment.passed_list.len(), 1);
	let failed = failed_list(&rewrite);
	assert_eq!(failed.len(), 1);
	assert!(failed[0].starts_with(&broken), "{failed:?}");
	assert_eq!(project.read(&broken), tool.broken.as_bytes());
}

fn assert_repaired(project: &Project, check: &Check, tool: &Tool, expected: &str) {
	let place = format!("sub/{name}", name = tool.name);
	project.write(&place, tool.bad);
	let path_list = [OsStr::new(&place)];

	let name_list = project.name_list();
	let first = project.judge(check, &path_list);

	assert_eq!(project.name_list(), name_list);
	assert_eq!(
		first.change_list.len(),
		1,
		"{text}",
		text = first.judgment.text
	);
	assert_eq!(
		first.judgment.failed_list[0].failure.finding_list[0].message,
		"not formatted"
	);
	assert_eq!(project.read(&place), tool.bad.as_bytes());
	assert_eq!(
		first.change_list[0].apply(project.root()).unwrap(),
		Applied::Written
	);
	assert_eq!(String::from_utf8_lossy(&project.read(&place)), expected);
	assert!(project.judge(check, &path_list).judgment.passed());
}

fn assert_tool(preset: &str) {
	let tool = TOOL_LIST.iter().find(|tool| tool.preset == preset).unwrap();
	if program_on_path(tool.program).is_none() {
		return;
	}
	let project = Project::new();
	project.write(format!("sub/{name}", name = tool.name), tool.bad);
	let setting = format!("preset = [\"{preset}\"]\n");
	let check = project.check(&setting);
	assert_repaired(&project, &check, tool, tool.good);
	assert_refused(&project, &check, tool);
	assert_encoding_refused(&project, &check, tool);
	if let Some((name, content)) = tool.config {
		project.write(name, content);
		assert_repaired(&project, &project.check(&setting), tool, tool.configured);
	}
	assert_eq!(project.scratch_count(), 0);
}

#[test]
fn rustfmt_repairs() {
	assert_tool("rustfmt");
}

#[test]
fn nixfmt_repairs() {
	assert_tool("nixfmt");
}

#[test]
fn shfmt_repairs() {
	assert_tool("shfmt");
}

#[test]
fn stylua_repairs() {
	assert_tool("stylua");
}

#[test]
fn ruff_repairs() {
	assert_tool("ruff-format");
}

#[test]
fn taplo_repairs() {
	assert_tool("taplo-format");
}

#[test]
fn biome_repairs() {
	assert_tool("biome-format");
}

#[test]
fn yamlfmt_repairs() {
	assert_tool("yamlfmt");
}

#[test]
fn rustfmt_list_finds_the_unformatted_and_the_broken_file_among_many() {
	if program_on_path("rustfmt").is_none() {
		return;
	}
	let project = Project::new();
	let name_list: Vec<String> = (0_u32..70)
		.map(|number| format!("src/f{number:02}.rs"))
		.collect();
	for name in &name_list {
		project.write(name, "fn a() {}\n");
	}
	project.write("src/f07.rs", "fn a( ) { }\n");
	project.write("src/f08.rs", "fn a( {\n");
	project.write("src/f09.rs", "mod f07;\nmod f08;\n");
	let check = project.check("preset = [\"rustfmt\"]\n");
	let path_list: Vec<&OsStr> = name_list.iter().map(OsStr::new).collect();

	let rewrite = project.judge(&check, &path_list);

	let failed = failed_list(&rewrite);
	assert_eq!(failed.len(), 2, "{failed:?}");
	assert_eq!(failed[0], "src/f07.rs:1: not formatted");
	assert!(failed[1].starts_with("src/f08.rs"));
	assert_eq!(rewrite.judgment.passed_list.len(), 68);
	assert!(rewrite.judgment.text.starts_with("$ rustfmt --check -l"));
}
