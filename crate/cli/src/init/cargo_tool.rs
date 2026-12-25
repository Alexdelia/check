use super::tool_rule::{BASE, ToolRule};

const CARGO: ToolRule = ToolRule {
	covered_list: &[
		"--all",
		"--all-targets",
		"--locked",
		"--no-deps",
		"--offline",
		"--quiet",
		"--workspace",
		"-q",
	],
	covered_pair_list: &["--message-format"],
	default_list: &["--workspace"],
	..BASE
};
const CARGO_TEST: ToolRule = ToolRule {
	config_flag_list: &["--config-file"],
	covered_list: &[
		"--all",
		"--locked",
		"--no-fail-fast",
		"--offline",
		"--quiet",
		"--show-missing-lines",
		"--workspace",
		"-q",
	],
	option_list: &[("--profile", "profile"), ("-P", "profile")],
	preset_list: &["test"],
	..CARGO
};
const COVERAGE: ToolRule = ToolRule {
	option_list: &[
		("--fail-under-functions", "function"),
		("--fail-under-lines", "line"),
		("--fail-under-regions", "region"),
		("--profile", "profile"),
		("-P", "profile"),
	],
	preset_list: &["coverage"],
	..CARGO_TEST
};
const DENY: ToolRule = ToolRule {
	config_flag_list: &["--config"],
	covered_list: &["--all-features", "--locked", "--offline", "all", "check"],
	covered_pair_list: &["--color", "--format"],
	preset_list: &["deny", "advisory"],
	..BASE
};
const MACHETE: ToolRule = ToolRule {
	covered_list: &["--skip-target-dir"],
	default_list: &["--skip-target-dir"],
	preset_list: &["machete"],
	..BASE
};
const OUTDATED: ToolRule = ToolRule {
	covered_list: &["--root-deps-only", "--workspace", "-R", "-w"],
	covered_pair_list: &["--color", "--exit-code", "--format"],
	default_list: &["--workspace", "--root-deps-only"],
	preset_list: &["outdated"],
	..BASE
};
pub(crate) const CARGO_TOOL_LIST: &[ToolRule] = &[
	ToolRule {
		end_key: Some("lint"),
		preset_list: &["clippy"],
		word_list: &["cargo", "clippy"],
		..CARGO
	},
	ToolRule {
		preset_list: &["clippy"],
		word_list: &["cargo", "check"],
		..CARGO
	},
	ToolRule {
		preset_list: &["doctest"],
		word_list: &["cargo", "test", "--doc"],
		..CARGO
	},
	ToolRule {
		word_list: &["cargo", "nextest", "run"],
		..CARGO_TEST
	},
	ToolRule {
		preset_list: &["test", "doctest"],
		word_list: &["cargo", "test"],
		..CARGO_TEST
	},
	ToolRule {
		word_list: &["cargo", "llvm-cov", "nextest"],
		..COVERAGE
	},
	ToolRule {
		word_list: &["cargo", "llvm-cov"],
		..COVERAGE
	},
	ToolRule {
		preset_list: &["rustdoc"],
		word_list: &["cargo", "doc"],
		..CARGO
	},
	ToolRule {
		covered_list: &["--", "--all", "--check"],
		preset_list: &["rustfmt"],
		word_list: &["cargo", "fmt"],
		..BASE
	},
	ToolRule {
		word_list: &["cargo", "deny"],
		..DENY
	},
	ToolRule {
		word_list: &["cargo-deny"],
		..DENY
	},
	ToolRule {
		word_list: &["cargo", "outdated"],
		..OUTDATED
	},
	ToolRule {
		word_list: &["cargo-outdated", "outdated"],
		..OUTDATED
	},
	ToolRule {
		word_list: &["cargo", "machete"],
		..MACHETE
	},
	ToolRule {
		word_list: &["cargo-machete"],
		..MACHETE
	},
];
