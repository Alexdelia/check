use finding::Parser;

use crate::preset::outline::{files, per_project};
use crate::preset::tool_argv::{ToolArgv, config_path_list, owned};
use crate::preset::workflow_source::source_reach;
use crate::{Kind, Preset, PresetFile, PresetInput, Stage, ToolCommand};

const WORKFLOW: &[&str] = &["/.github/workflows/*.yaml", "/.github/workflows/*.yml"];

const WORKFLOW_FILE: PresetFile = files(&[
	"/.github/actionlint.yaml",
	"/.github/actionlint.yml",
	"/.github/workflows/*.yaml",
	"/.github/workflows/*.yml",
	"action.yaml",
	"action.yml",
]);

pub(super) const PRESET_LIST: &[Preset] = &[Preset {
	detect: WORKFLOW,
	file: WORKFLOW_FILE,
	program: Some("actionlint"),
	reach: |input| source_reach(input, WORKFLOW_FILE.include),
	stage: Stage::Commit,
	..per_project("actionlint", "GitHub workflows lint", |input| {
		Ok(Kind::Command(actionlint(input)))
	})
}];

fn actionlint(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		argv: ToolArgv::new(input, &["actionlint", "-no-color", "-oneline"])
			.config("-config-file")
			.argument(&[])
			.done(),
		config_path_list: config_path_list(input),
		finding_exit_list: vec![1],
		listing: owned(&["**"]),
		optional_program_list: owned(&["pyflakes"]),
		parser: Parser::Gcc,
		pass_exit_list: vec![0],
		program_list: owned(&["shellcheck"]),
		..ToolCommand::default()
	}
}
