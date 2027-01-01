use crate::preset::test_support::Request;
use crate::preset_sign::SIGN_LIST;
use crate::{Kind, Preset, preset_list};

fn detail(preset: &Preset) -> String {
	let kind = Request::default()
		.with_required(preset)
		.build(preset.name)
		.unwrap();
	let row_list = match kind {
		Kind::Command(command) => {
			let exit_list: Vec<String> = command
				.finding_exit_list
				.iter()
				.map(ToString::to_string)
				.collect();
			vec![
				row("config", &command.config_name_list),
				row("home", &command.home_config_list),
				row("program", &command.program_list),
				row("optional program", &command.optional_program_list),
				row("finding exit", &exit_list),
				row("listing", &command.listing),
			]
		}
		Kind::Format(format) => vec![
			row("config", &format.config_name_list),
			row("home", &format.home_config_list),
			row("program", &format.program_list),
			row("listing", &format.listing),
		],
		Kind::Policy(_) | Kind::Test(_) => return String::new(),
	};
	row_list.into_iter().flatten().collect()
}

fn judge(preset: &Preset) -> String {
	let kind = Request::default()
		.with_required(preset)
		.build(preset.name)
		.unwrap();
	let Kind::Command(command) = kind else {
		return String::new();
	};
	format!(
		"\tparser: {parser:?}\n\twarning fails: {fails}\n",
		parser = command.parser,
		fails = command.warning_fails
	)
}

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}

fn row(name: &str, text_list: &[String]) -> Option<String> {
	(!text_list.is_empty()).then(|| format!("\t{name}: {text}\n", text = text_list.join(" ")))
}

fn scope(preset: &Preset) -> String {
	let file = preset.file;
	let sign = SIGN_LIST.iter().find(|sign| sign.preset == preset.name);
	let kind = if file.text { "text" } else { "any" };
	[
		row("file", &owned(file.include)),
		row("exclude", &owned(file.exclude)),
		row("shebang", &owned(file.shebang)),
		row("content", &owned(&[kind])),
		row("detect", &owned(sign.map_or(&[], |known| known.file))),
		row(
			"detected config",
			&owned(sign.map_or(&[], |known| known.config)),
		),
		row(
			"config found alone",
			&owned(sign.map_or(&[], |known| known.config_place)),
		),
		row("env", &owned(preset.env)),
		row("hint", &owned(preset.hint.as_slice())),
	]
	.into_iter()
	.flatten()
	.collect()
}

fn shown(preset: &Preset) -> String {
	format!(
		"{name}\n{scope}{detail}{judge}",
		name = preset.name,
		scope = scope(preset),
		detail = detail(preset),
		judge = judge(preset)
	)
}

#[test]
fn what_each_preset_reads_and_how_it_is_judged() {
	let text: String = preset_list().iter().map(shown).collect();

	insta::assert_snapshot!("preset_lookup", text);
}
