use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::check_table::CheckTable;
use crate::check_value::CheckValue;
use crate::entry::Entry;
use crate::input_value::InputValue;
use crate::key::{KeyPlace, option_list};
use crate::merged::section;
use crate::path_choice::PathChoice;
use crate::preset::cargo::{ENV, INPUT};
use crate::preset::policy::repairs;
use crate::preset::preset_code::{PresetCode, PresetKindName, reach};
use crate::preset::preset_section::PresetSection;
use crate::preset::preset_tool::PresetTool;
use crate::preset::{PresetBuild, PresetJudge};
use crate::project_view::ProjectView;
use crate::source::Source;
use crate::{CacheRule, Preset, PresetFile, PresetUnit, SettingError, Stage, Subject};

const EVERY_FILE: &[&str] = &["**"];
const PACKAGE: &str = "package";
const PRESET: &str = "preset";

pub(crate) fn parsed(name: &'static str, text: &str) -> Result<Preset, SettingError> {
	let source = Source::new(PathBuf::from(format!("{name}.toml")), 0, text.to_owned());
	let document = source.document()?;
	let (section_list, entry_list): (Vec<Entry<'_>>, Vec<Entry<'_>>) =
		Entry::list_of(&source, &document)
			.into_iter()
			.partition(|entry| matches!(entry.key, PACKAGE | PRESET));
	let mut given = PresetSection::default();
	for entry in &section_list {
		if entry.key == PRESET {
			given = PresetSection::read(entry)?;
		} else {
			drop(section(entry, KeyPlace::Package)?);
		}
	}
	let table = CheckTable {
		entry_map: entry_list
			.into_iter()
			.map(|entry| (entry.key, entry))
			.collect(),
		env_map: BTreeMap::new(),
		listed: None,
		name,
		place: source.place(0),
	};
	let value = CheckValue::read(&table, &ProjectView::new(&|_| Ok(None), None))?;
	let code = PresetCode::find(name, given.kind, &value).ok_or_else(|| {
		source
			.place(0)
			.error(format!("no policy is named '{name}'"))
	})?;
	Ok(assembled(name, code, value, given))
}

fn assembled(
	name: &'static str,
	code: PresetCode,
	value: CheckValue,
	given: PresetSection,
) -> Preset {
	let unit = unit(code, &value, &given);
	let file = file(code, unit, &value, &given);
	let program = value
		.command
		.as_ref()
		.or(value.format.as_ref())
		.and_then(|argv| argv.first())
		.map(|program| fixed(program.clone()));
	Preset {
		cache: value.cache.unwrap_or(CacheRule::Content),
		description: fixed(value.description.clone().unwrap_or_default()),
		env: if code.compiles() {
			ENV
		} else {
			fixed_list(value.pass_env.clone().unwrap_or_default())
		},
		file,
		hint: value.hint.clone().map(fixed),
		lane: value.lane.clone().map(fixed),
		name,
		network: value.network.unwrap_or_default(),
		option: option_list(name).leak(),
		program,
		replaces: given.replaces.clone().leak(),
		slot: value.slot,
		stage: value.stage.unwrap_or(Stage::Commit),
		subject: subject(code, unit, &value, given.kind),
		unit,
		fix: value.fix.is_some() || value.format.is_some() || repairs(name),
		judge: PresetJudge::new(
			match code {
				PresetCode::Policy(build) => PresetBuild::Plain(build),
				PresetCode::Compile(build) | PresetCode::Tool(build) => PresetBuild::Tool(
					build,
					Box::leak(Box::new(PresetTool::new(name, value, given))),
				),
			},
			reach(name),
		),
	}
}

fn file(
	code: PresetCode,
	unit: PresetUnit,
	value: &CheckValue,
	given: &PresetSection,
) -> PresetFile {
	if code.compiles() {
		return INPUT;
	}
	let pattern_list =
		|choice: Option<&PathChoice>| choice.map(|found| fixed_list(found.glob_list.clone()));
	let include = match unit {
		PresetUnit::File | PresetUnit::Folder => pattern_list(value.file.as_ref()),
		PresetUnit::Project => value
			.input
			.as_ref()
			.map(|input| fixed_list(InputValue::pattern_list(input).to_vec())),
	};
	let every: &[&str] = if value.stage == Some(Stage::Message) {
		&[]
	} else {
		EVERY_FILE
	};
	PresetFile {
		exclude: pattern_list(value.exclude.as_ref()).unwrap_or_default(),
		include: include.unwrap_or(every),
		shebang: fixed_list(given.shebang.clone()),
		text: given.text,
	}
}

fn fixed(text: String) -> &'static str {
	text.leak()
}

fn fixed_list(text_list: Vec<String>) -> &'static [&'static str] {
	text_list.into_iter().map(fixed).collect::<Vec<_>>().leak()
}

const fn subject(
	code: PresetCode,
	unit: PresetUnit,
	value: &CheckValue,
	kind: Option<PresetKindName>,
) -> Subject {
	match (code, unit, kind) {
		(_, PresetUnit::Folder, _) => Subject::PresetFolder,
		(PresetCode::Policy(_), _, _) if matches!(value.stage, Some(Stage::Message)) => {
			Subject::Message
		}
		(PresetCode::Policy(_), _, _) => Subject::Policy,
		(_, _, Some(PresetKindName::Test)) => Subject::Test,
		_ if value.format.is_some() => Subject::PresetFormat,
		_ => Subject::PresetCommand,
	}
}

const fn unit(code: PresetCode, value: &CheckValue, given: &PresetSection) -> PresetUnit {
	if let Some(wanted) = given.unit {
		return wanted;
	}
	let judges_file = matches!(code, PresetCode::Policy(_))
		|| value.file.is_some()
		|| given.text
		|| !given.shebang.is_empty();
	if judges_file {
		PresetUnit::File
	} else {
		PresetUnit::Project
	}
}
