use app::Exit;
use serde::Serialize;
use serde_json::json;
use setting::{Kind, Preset, PresetUnit, Project, Stage, UnitRule, preset_list};
use ui::resource::{command, diagnostic, label, value};
use ui::{Fragment, Label};

use crate::command::ListArgument;
use crate::failure::Failure;
use crate::failure_document::VERSION;
use crate::machine::verify_git;
use crate::process_host::ProcessHost;
use crate::screen::Screen;
use crate::table::Cell;

const DISABLED: &str = "disabled";
const NOTHING: &str = "-";
const REPAIRED: &str = "fix";
const SHOWN_PATTERN_COUNT: usize = 2;

#[derive(Debug, Serialize)]
struct ListedCheck {
	command: Option<Vec<String>>,
	description: Option<String>,
	name: String,
	preset: Option<String>,
	stage: &'static str,
	unit: String,
}

#[derive(Debug, Serialize)]
struct ListedPreset {
	description: &'static str,
	file: &'static [&'static str],
	fix: bool,
	name: &'static str,
	option: &'static [&'static str],
	program: Option<&'static str>,
	stage: &'static str,
	unit: String,
}

pub(crate) fn list_command(
	argument: &ListArgument,
	host: &ProcessHost,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	verify_git(host)?;
	if argument.preset {
		listed_preset(argument.json, screen)?;
	} else {
		let project = host
			.found_setting(&host.worktree_request(argument.config.path.as_deref()))?
			.project;
		for warning in &project.warning_list {
			screen.warning(ui::prose!("{}", diagnostic(None, None, warning)), None)?;
		}
		listed_check(&project, argument.json, screen)?;
	}
	Ok(Exit::Ok)
}

pub(crate) const fn stage_name(stage: Stage) -> &'static str {
	match stage {
		Stage::Commit => "commit",
		Stage::Manual => "manual",
		Stage::Message => "message",
		Stage::Push => "push",
	}
}

fn argv(kind: &Kind) -> Option<Vec<String>> {
	match kind {
		Kind::Command(tool) => Some(tool.argv.clone()),
		Kind::Format(tool) => Some(tool.argv.clone()),
		Kind::Policy(_) | Kind::Test(_) => None,
	}
}

fn judged_text(preset: &Preset) -> String {
	let pattern_list = match preset.unit {
		PresetUnit::File => preset.file.include,
		PresetUnit::Folder => return "folder".to_owned(),
		PresetUnit::Project => return "project".to_owned(),
	};
	let shown = pattern_list
		.iter()
		.take(SHOWN_PATTERN_COUNT)
		.copied()
		.collect::<Vec<_>>()
		.join(" ");
	match pattern_list.len().saturating_sub(SHOWN_PATTERN_COUNT) {
		0 if shown.is_empty() => NOTHING.to_owned(),
		0 => shown,
		rest => format!("{shown} +{rest}"),
	}
}

fn listed_check(project: &Project, json: bool, screen: &mut Screen<'_>) -> Result<(), Failure> {
	let listed: Vec<ListedCheck> = project
		.check_list
		.iter()
		.map(|check| ListedCheck {
			command: check.preset.is_none().then(|| argv(&check.kind)).flatten(),
			description: check.description.clone(),
			name: check.name.clone(),
			preset: check.preset.clone(),
			stage: stage_name(check.stage),
			unit: unit_text(&check.unit),
		})
		.collect();
	if json {
		return screen.document(&json!({
			"check": listed,
			"disabled": project.disabled_list,
			"version": VERSION,
		}));
	}
	let row_list: Vec<Vec<Cell>> = listed
		.iter()
		.map(|check| {
			let subject = check.command.as_ref().map_or_else(
				|| value(check.preset.as_deref().unwrap_or(NOTHING)),
				|argv| {
					let word_list: Vec<&str> = argv.iter().map(String::as_str).collect();
					command(&word_list)
				},
			);
			vec![
				Cell::new(named(&check.name)),
				Cell::new(value(check.stage)),
				Cell::new(value(&check.unit)),
				Cell::new(subject),
			]
		})
		.chain(
			project
				.disabled_list
				.iter()
				.map(|name| vec![Cell::new(named(name)), Cell::new(value(DISABLED))]),
		)
		.collect();
	screen.table(&row_list)
}

fn listed_preset(json: bool, screen: &mut Screen<'_>) -> Result<(), Failure> {
	if json {
		let listed: Vec<ListedPreset> = preset_list().iter().map(preset_field).collect();
		return screen.document(&json!({ "version": VERSION, "preset": listed }));
	}
	let row_list: Vec<Vec<Cell>> = preset_list()
		.iter()
		.map(|preset| {
			vec![
				Cell::new(named(preset.name)),
				Cell::new(value(preset.program.unwrap_or(NOTHING))),
				Cell::new(value(stage_name(preset.stage))),
				Cell::new(value(&judged_text(preset))),
				Cell::new(value(if preset.fix { REPAIRED } else { NOTHING })),
				Cell::new(value(preset.description)),
				Cell::new(value(&preset.option.join(" "))),
			]
		})
		.collect();
	screen.table(&row_list)
}

fn named(name: &str) -> Fragment {
	Label::parse(name).map_or_else(|_| value(name), label)
}

fn preset_field(preset: &Preset) -> ListedPreset {
	ListedPreset {
		description: preset.description,
		file: preset.file.include,
		fix: preset.fix,
		name: preset.name,
		option: preset.option,
		program: preset.program,
		stage: stage_name(preset.stage),
		unit: unit_text(&preset.unit_rule()),
	}
}

fn unit_text(unit: &UnitRule) -> String {
	match unit {
		UnitRule::Directory(folder) => {
			let name_list: Vec<String> = folder
				.marker_list
				.iter()
				.map(|marker| marker.path.display().to_string())
				.collect();
			format!("directory:{list}", list = name_list.join(","))
		}
		UnitRule::File => "file".to_owned(),
		UnitRule::Project => "project".to_owned(),
	}
}
