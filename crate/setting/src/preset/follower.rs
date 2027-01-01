use std::path::PathBuf;

use crate::preset::Reach;
use crate::preset::biome_extend::BIOME_EXTEND;
use crate::preset::biome_reach::{format_reach as biome_format_reach, lint_reach as biome_reach};
use crate::preset::gitleaks_extend::GITLEAKS_EXTEND;
use crate::preset::nearest_config::NearestConfig;
use crate::preset::ruff_extend::RUFF_EXTEND;
use crate::preset::shell_source::source_reach as shell_reach;
use crate::preset::statix_config::StatixConfig;
use crate::preset::taplo_config::TaploConfig;
use crate::preset::tombi_schema::{
	format_reach as tombi_format_reach, lint_reach as tombi_reach, schema_path_list,
};
use crate::preset::tool_argv::config_path_list;
use crate::preset::workflow_source::source_reach as workflow_reach;
use crate::preset::yamllint_extend::{YAMLLINT_EXTEND, yamllint_reach};
use crate::{PresetInput, PresetReach};

pub(super) fn path_list(name: &str, input: &PresetInput<'_>) -> Vec<PathBuf> {
	match name {
		"biome" | "biome-format" => BIOME_EXTEND.path_list(input),
		"gitleaks" => GITLEAKS_EXTEND.path_list(input),
		"ruff" | "ruff-format" => RUFF_EXTEND.path_list(input),
		"tombi" | "tombi-format" => schema_path_list(input),
		"yamllint" => YAMLLINT_EXTEND.path_list(input),
		_ => config_path_list(input),
	}
}

pub(super) fn reach(name: &str) -> Reach {
	match name {
		"actionlint" => workflow_reach,
		"biome" => |_, input| biome_reach(input),
		"biome-format" => |_, input| biome_format_reach(input),
		"shellcheck" => |_, input| shell_reach(input),
		"tombi" => |_, input| tombi_reach(input),
		"tombi-format" => |_, input| tombi_format_reach(input),
		"yamllint" => |_, input| yamllint_reach(input),
		_ => |_, _| PresetReach::default(),
	}
}

pub(super) fn verify(
	name: &str,
	input: &PresetInput<'_>,
	config_list: &[&str],
) -> Result<(), String> {
	match name {
		"statix" => NearestConfig::verify::<StatixConfig>(input, config_list),
		"taplo-format" => NearestConfig::verify::<TaploConfig>(input, config_list),
		_ => Ok(()),
	}
}
