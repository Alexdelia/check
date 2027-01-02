use super::cargo_tool::CARGO_TOOL_LIST;
use super::command_line::program_name;

pub(crate) const BASE: ToolRule = ToolRule {
	config_flag_list: &[],
	covered_list: &[],
	covered_pair_list: &[],
	default_list: &[],
	end_key: None,
	option_list: &[],
	positional_key: None,
	preset_list: &[],
	word_list: &[],
};
const NIXFMT: ToolRule = ToolRule {
	covered_list: &["--check", "-c"],
	preset_list: &["nixfmt"],
	..BASE
};
const TOOL_LIST: &[ToolRule] = &[
	ToolRule {
		config_flag_list: &["--config-path"],
		covered_list: &["--check", "--config=skip_children=true"],
		covered_pair_list: &["--color", "--emit"],
		option_list: &[("--edition", "edition")],
		preset_list: &["rustfmt"],
		word_list: &["rustfmt"],
		..BASE
	},
	ToolRule {
		covered_list: &["--fail", "--no-progress", "--quiet", "-f", "-q"],
		covered_pair_list: &["--output-format", "-o"],
		preset_list: &["deadnix"],
		word_list: &["deadnix"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		covered_pair_list: &["--format", "-o"],
		preset_list: &["statix"],
		word_list: &["statix", "check"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		preset_list: &["statix"],
		word_list: &["statix", "fix"],
		..BASE
	},
	ToolRule {
		word_list: &["nixfmt"],
		..NIXFMT
	},
	ToolRule {
		word_list: &["nixfmt-rfc-style"],
		..NIXFMT
	},
	ToolRule {
		covered_list: &["--no-build"],
		preset_list: &["nix-flake"],
		word_list: &["nix", "flake", "check"],
		..BASE
	},
	ToolRule {
		covered_list: &["--no-link", "--print-build-logs", "-L"],
		positional_key: Some("attribute"),
		preset_list: &["nix-build"],
		word_list: &["nix", "build"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--rcfile"],
		covered_pair_list: &["--color", "--format", "-f"],
		preset_list: &["shellcheck"],
		word_list: &["shellcheck"],
		..BASE
	},
	ToolRule {
		covered_list: &[
			"--apply-ignore",
			"--diff",
			"--list",
			"--write",
			"-d",
			"-i=0",
			"-l",
			"-w",
		],
		preset_list: &["shfmt"],
		word_list: &["shfmt"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		covered_list: &["--diff", "--force-exclude", "--write-changes", "-w"],
		covered_pair_list: &["--color", "--format"],
		preset_list: &["typos"],
		word_list: &["typos"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		covered_list: &[
			"--no-banner",
			"--pre-commit",
			"--redact",
			"--staged",
			"--verbose",
			"-v",
			"detect",
			"dir",
			"git",
			"protect",
			"stdin",
		],
		preset_list: &["gitleaks"],
		word_list: &["gitleaks"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config"],
		covered_list: &["--check", "--diff", "--force-exclude", "--no-cache"],
		preset_list: &["ruff-format"],
		word_list: &["ruff", "format"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config"],
		covered_list: &[
			"--exit-non-zero-on-fix",
			"--fix",
			"--force-exclude",
			"--no-cache",
			"check",
		],
		covered_pair_list: &["--output-format"],
		preset_list: &["ruff"],
		word_list: &["ruff"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config-file"],
		preset_list: &["ty"],
		word_list: &["ty", "check"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config-file", "-c"],
		covered_pair_list: &["--format", "-f"],
		preset_list: &["yamllint"],
		word_list: &["yamllint"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--conf", "-conf"],
		covered_list: &["-dry", "-lint"],
		preset_list: &["yamlfmt"],
		word_list: &["yamlfmt"],
		..BASE
	},
	ToolRule {
		covered_list: &["--check", "--no-cache", "--offline", "--quiet"],
		preset_list: &["tombi-format"],
		word_list: &["tombi", "format"],
		..BASE
	},
	ToolRule {
		covered_list: &["--no-cache", "--offline", "--quiet"],
		preset_list: &["tombi"],
		word_list: &["tombi", "lint"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		covered_list: &["--check", "--diff"],
		preset_list: &["taplo-format"],
		word_list: &["taplo", "format"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		covered_list: &["--check", "--diff"],
		preset_list: &["taplo-format"],
		word_list: &["taplo", "fmt"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config-path"],
		covered_list: &["--no-errors-on-unmatched", "--write"],
		preset_list: &["biome-format"],
		word_list: &["biome", "format"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config-path"],
		covered_list: &["--no-errors-on-unmatched", "--write"],
		preset_list: &["biome"],
		word_list: &["biome", "check"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config-path", "-f"],
		covered_list: &["--check"],
		preset_list: &["stylua"],
		word_list: &["stylua"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["--config", "-c"],
		covered_pair_list: &["--format", "-f"],
		preset_list: &["hadolint"],
		word_list: &["hadolint"],
		..BASE
	},
	ToolRule {
		config_flag_list: &["-config-file"],
		covered_list: &["-color", "-no-color"],
		preset_list: &["actionlint"],
		word_list: &["actionlint"],
		..BASE
	},
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct ToolRule {
	pub config_flag_list: &'static [&'static str],
	pub covered_list: &'static [&'static str],
	pub covered_pair_list: &'static [&'static str],
	pub default_list: &'static [&'static str],
	pub end_key: Option<&'static str>,
	pub option_list: &'static [(&'static str, &'static str)],
	pub positional_key: Option<&'static str>,
	pub preset_list: &'static [&'static str],
	pub word_list: &'static [&'static str],
}

impl ToolRule {
	pub(crate) fn find(word_list: &[String]) -> Option<&'static Self> {
		CARGO_TOOL_LIST
			.iter()
			.chain(TOOL_LIST)
			.find(|rule| rule.starts(word_list))
	}

	fn starts(&self, word_list: &[String]) -> bool {
		word_list.len() >= self.word_list.len()
			&& self.word_list.iter().zip(word_list).enumerate().all(
				|(position, (&wanted, word))| {
					let given = if position == 0 {
						program_name(word)
					} else {
						word
					};
					given == wanted
				},
			)
	}
}
