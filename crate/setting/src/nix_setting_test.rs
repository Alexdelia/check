use std::path::{Path, PathBuf};

use crate::{FILE_NAME, NixSetting, Project, ProjectView, SettingError, load_view};

const ROOT: &str = "[shell]\nnix = true\nconfig = true\n";

fn loaded(root: &str, from_nix: Option<&str>) -> Result<Project, SettingError> {
	let nix_setting = from_nix.map(|text| NixSetting {
		path: PathBuf::from("/nix/store/abc-check.toml"),
		text: text.to_owned(),
	});
	let read = |path: &Path| {
		Ok(match path.to_str().unwrap() {
			FILE_NAME => Some(root.to_owned()),
			"dx/rust.toml" => Some("preset = [\"rustfmt\"]\n".to_owned()),
			"dx/shell.toml" => Some(ROOT.to_owned()),
			_ => None,
		})
	};
	load_view(
		Path::new(FILE_NAME),
		ProjectView::new(&read, None).with_nix_setting(nix_setting.as_ref()),
	)
}

#[test]
fn checks_come_from_nix_and_the_shell_from_the_root_file() {
	let project = loaded(
		ROOT,
		Some("extend = [\"dx/rust.toml\"]\npreset = [\"typos\"]\ntimeout = \"3m\"\n"),
	)
	.unwrap();

	let name_list: Vec<&str> = project
		.check_list
		.iter()
		.map(|check| check.name.as_str())
		.collect();
	assert_eq!(name_list, ["rustfmt", "typos"]);
	assert!(project.shell.has_config);
	assert_eq!(
		project.source_list,
		["dx/rust.toml", FILE_NAME].map(PathBuf::from)
	);
}

#[test]
fn mistake_names_the_path_of_the_key_or_the_line_to_repair() {
	let told = |root: &str, from_nix: Option<&str>| {
		let error = loaded(root, from_nix).unwrap_err();
		format!("{error}\nhelp: {help:?}", help = error.help)
	};
	let shown = [
		(ROOT, Some("[check.shellcheck]\narguments = [\"--x\"]\n")),
		(ROOT, Some("presets = [\"typos\"]\n")),
		(ROOT, Some("preset = [\"typo\"]\n")),
		(ROOT, Some("[check.own]\ncommand = \"jq .\"\n")),
		(ROOT, Some("[check.typos]\nconfig = \"gone.toml\"\n")),
		(ROOT, Some("[shell]\nnix = true\n")),
		(ROOT, Some("minimum_version = \"900.0.0\"\n")),
		(
			"minimum_version = \"900.0.0\"\n[shell]\nnix = true\nconfig = true\n",
			Some(""),
		),
		(
			"preset = [\"typos\"]\n[shell]\nnix = true\nconfig = true\n",
			Some(""),
		),
		(
			"[shell]\nnix = true\nconfig = true\n[check.typos]\n",
			Some(""),
		),
		("extend = [\"dx/shell.toml\"]\n", None),
		(ROOT, None),
	]
	.map(|(root, from_nix)| told(root, from_nix))
	.join("\n\n");

	insta::assert_snapshot!(shown);
}
