use std::io;
use std::iter::once;
use std::path::Path;

use crate::load::load_with;
use crate::{FILE_NAME, FileRule, Preset, preset_list};

const DEV_SHELL_MARK_LIST: [&str; 2] = ["devShell", "mkShell"];
const FLAKE_FILE: &str = "flake.nix";
const LINE_WIDTH: usize = 80;

#[must_use]
pub fn initial_file(
	path_list: &[&Path],
	read: &dyn Fn(&Path) -> Option<String>,
	installed: &dyn Fn(&str) -> bool,
) -> String {
	initial_file_with(path_list, read, installed, preset_list())
}

pub(crate) fn initial_file_with(
	path_list: &[&Path],
	read: &dyn Fn(&Path) -> Option<String>,
	installed: &dyn Fn(&str) -> bool,
	preset_list: &[Preset],
) -> String {
	let (plain_list, table_list): (Vec<&Preset>, Vec<&Preset>) = preset_list
		.iter()
		.filter(|preset| {
			preset.program.is_none_or(installed)
				&& detects(preset, path_list)
				&& loads(preset, read, preset_list)
		})
		.partition(|preset| preset.option.is_empty());
	let shell = read(Path::new(FLAKE_FILE))
		.is_some_and(|flake| holds_dev_shell(&flake))
		.then(|| "\n[shell]\nnix = true\n".to_owned());
	let table_text = table_list
		.into_iter()
		.map(|preset| table_header(preset.name));
	once(list_text(&plain_list))
		.chain(shell)
		.chain(table_text)
		.collect()
}

fn detects(preset: &Preset, path_list: &[&Path]) -> bool {
	let pattern_list: Vec<String> = preset.detect.iter().map(|&text| text.to_owned()).collect();
	FileRule::new(&pattern_list, &[])
		.is_ok_and(|rule| path_list.iter().any(|path| rule.selects(path)))
}

fn holds_dev_shell(flake: &str) -> bool {
	flake
		.lines()
		.map(|line| line.split('#').next().unwrap_or_default())
		.any(|code| DEV_SHELL_MARK_LIST.iter().any(|mark| code.contains(mark)))
}

fn list_text(plain_list: &[&Preset]) -> String {
	let name_list: Vec<String> = plain_list
		.iter()
		.map(|preset| format!("\"{name}\"", name = preset.name))
		.collect();
	let line = format!("preset = [{list}]\n", list = name_list.join(", "));
	if line.len() <= LINE_WIDTH {
		return line;
	}
	let row_text = name_list.join(",\n\t");
	format!("preset = [\n\t{row_text},\n]\n")
}

fn loads(preset: &Preset, read: &dyn Fn(&Path) -> Option<String>, preset_list: &[Preset]) -> bool {
	let file = Path::new(FILE_NAME);
	let text = table_header(preset.name);
	let read_sample = |path: &Path| -> io::Result<Option<String>> {
		Ok(if path == file {
			Some(text.clone())
		} else {
			read(path)
		})
	};
	load_with(file, &read_sample, preset_list).is_ok()
}

fn table_header(name: &str) -> String {
	format!("\n[check.{name}]\n")
}
