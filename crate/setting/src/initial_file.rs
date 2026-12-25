use std::io;
use std::iter::once;
use std::path::Path;

use crate::initial_config::{config_to_give, matching};
use crate::load::load_with;
use crate::manifest::MANIFEST;
use crate::project_view::ProjectView;
use crate::{FILE_NAME, Listing, Preset, preset_list};

const DEV_SHELL_MARK_LIST: [&str; 2] = ["devShell", "mkShell"];
const FLAKE_FILE: &str = "flake.nix";
const LINE_WIDTH: usize = 80;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InitialFile {
	pub left_out_list: Vec<LeftOut>,
	pub text: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LeftOut {
	pub preset: String,
	pub program: String,
}

struct Proposal<'preset> {
	name: &'preset str,
	program: Option<&'preset str>,
	table: Option<String>,
}

#[must_use]
pub fn initial_file(
	path_list: &[&Path],
	read: &dyn Fn(&Path) -> Option<String>,
	installed: &dyn Fn(&str) -> bool,
) -> InitialFile {
	initial_file_with(path_list, read, installed, preset_list())
}

pub(crate) fn initial_file_with(
	path_list: &[&Path],
	read: &dyn Fn(&Path) -> Option<String>,
	installed: &dyn Fn(&str) -> bool,
	preset_list: &[Preset],
) -> InitialFile {
	let (proposal_list, left_out_list): (Vec<Proposal<'_>>, Vec<Proposal<'_>>) = preset_list
		.iter()
		.filter(|preset| matching(preset.detect, path_list).next().is_some())
		.map(|preset| proposal(preset, path_list))
		.filter(|proposal| loads(proposal, path_list, read, preset_list))
		.partition(|proposal| proposal.program.is_none_or(installed));
	InitialFile {
		left_out_list: left_out_list
			.into_iter()
			.filter_map(|proposal| {
				Some(LeftOut {
					preset: proposal.name.to_owned(),
					program: proposal.program?.to_owned(),
				})
			})
			.collect(),
		text: text(&proposal_list, read),
	}
}

fn holds_dev_shell(flake: &str) -> bool {
	flake
		.lines()
		.map(|line| line.split('#').next().unwrap_or_default())
		.any(|code| DEV_SHELL_MARK_LIST.iter().any(|mark| code.contains(mark)))
}

fn list_text(name_list: &[&str]) -> String {
	let quoted_list: Vec<String> = name_list.iter().map(|name| format!("\"{name}\"")).collect();
	let line = format!("preset = [{list}]\n", list = quoted_list.join(", "));
	if line.len() <= LINE_WIDTH {
		return line;
	}
	let row_text = quoted_list.join(",\n\t");
	format!("preset = [\n\t{row_text},\n]\n")
}

fn loads(
	proposal: &Proposal<'_>,
	path_list: &[&Path],
	read: &dyn Fn(&Path) -> Option<String>,
	preset_list: &[Preset],
) -> bool {
	let file = Path::new(FILE_NAME);
	let text = proposal
		.table
		.clone()
		.unwrap_or_else(|| list_text(&[proposal.name]));
	let read_sample = |path: &Path| -> io::Result<Option<String>> {
		Ok(if path == file {
			Some(text.clone())
		} else {
			read(path)
		})
	};
	let read_manifest = |wanted_list: &[&Path]| {
		wanted_list
			.iter()
			.map(|path| {
				path.ends_with(MANIFEST)
					.then(|| read(path).map(String::into_bytes))?
			})
			.collect()
	};
	let listing = Listing {
		path_list,
		read_list: &read_manifest,
	};
	let view = ProjectView::new(&read_sample, Some(listing));
	load_with(file, view, preset_list).is_ok()
}

fn proposal<'preset>(preset: &'preset Preset, path_list: &[&Path]) -> Proposal<'preset> {
	let config = config_to_give(preset, path_list).and_then(Path::to_str);
	let line =
		config.map_or_default(|path| format!("config = {path}\n", path = toml::Value::from(path)));
	Proposal {
		name: preset.name,
		program: preset.program,
		table: (config.is_some() || !preset.option.is_empty())
			.then(|| format!("\n[check.{name}]\n{line}", name = preset.name)),
	}
}

fn text(proposal_list: &[Proposal<'_>], read: &dyn Fn(&Path) -> Option<String>) -> String {
	let plain_list: Vec<&str> = proposal_list
		.iter()
		.filter(|proposal| proposal.table.is_none())
		.map(|proposal| proposal.name)
		.collect();
	let shell = read(Path::new(FLAKE_FILE))
		.is_some_and(|flake| holds_dev_shell(&flake))
		.then(|| "\n[shell]\nnix = true\n".to_owned());
	once(list_text(&plain_list))
		.chain(shell)
		.chain(
			proposal_list
				.iter()
				.filter_map(|proposal| proposal.table.clone()),
		)
		.collect()
}
