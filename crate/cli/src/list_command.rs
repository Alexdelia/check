use app::Exit;
use serde::Serialize;
use serde_json::json;
use setting::{Kind, Preset, Project, Stage, UnitRule, preset_list};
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
const NO_PROGRAM: &str = "-";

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
				|| value(check.preset.as_deref().unwrap_or(NO_PROGRAM)),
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
				Cell::new(value(preset.program.unwrap_or(NO_PROGRAM))),
				Cell::new(value(stage_name(preset.stage))),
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
		name: preset.name,
		option: preset.option,
		program: preset.program,
		stage: stage_name(preset.stage),
		unit: unit_text(&UnitRule::from(preset.unit)),
	}
}

fn unit_text(unit: &UnitRule) -> String {
	match unit {
		UnitRule::Directory { marker } => format!("directory:{marker}"),
		UnitRule::File => "file".to_owned(),
		UnitRule::Project => "project".to_owned(),
	}
}
