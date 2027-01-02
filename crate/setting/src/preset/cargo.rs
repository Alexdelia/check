use std::path::Path;

use crate::preset::option_value::{percentage, text};
use crate::preset::outside_package::outside_list;
use crate::preset::preset_tool::PresetTool;
use crate::preset::tool_argv::owned;
use crate::preset::tool_template::ToolTemplate;
use crate::{
	CoverageRule, FileRule, Kind, PresetFile, PresetInput, TestRule, ToolCommand,
	VARIANT_PLACEHOLDER,
};

const CONFIG: &[&str] = &[
	".cargo/config",
	".cargo/config.toml",
	"rust-toolchain",
	"rust-toolchain.toml",
];
const COVERAGE_PROGRAM: &str = "cargo-llvm-cov";
pub(super) const ENV: &[&str] = &[
	"AR",
	"BINDGEN_EXTRA_CLANG_ARGS",
	"CARGO_BUILD_RUSTDOCFLAGS",
	"CARGO_BUILD_RUSTFLAGS",
	"CARGO_BUILD_TARGET",
	"CARGO_ENCODED_RUSTDOCFLAGS",
	"CARGO_ENCODED_RUSTFLAGS",
	"CARGO_PROFILE_*",
	"CARGO_REGISTRIES_*_INDEX",
	"CARGO_REGISTRY_DEFAULT",
	"CARGO_TARGET_*_LINKER",
	"CARGO_TARGET_*_RUNNER",
	"CARGO_TARGET_*_RUSTDOCFLAGS",
	"CARGO_TARGET_*_RUSTFLAGS",
	"CC",
	"CFLAGS",
	"CXX",
	"CXXFLAGS",
	"LDFLAGS",
	"LIBCLANG_PATH",
	"PKG_CONFIG*",
	"RUSTC",
	"RUSTC_BOOTSTRAP",
	"RUSTC_WORKSPACE_WRAPPER",
	"RUSTC_WRAPPER",
	"RUSTDOC",
	"RUSTDOCFLAGS",
	"RUSTFLAGS",
	"RUSTUP_TOOLCHAIN",
	"RUST_MIN_STACK",
];
const FULL_COVERAGE: f64 = 100.0;
const HOME_CONFIG: &[&str] = &[".cargo/config", ".cargo/config.toml"];
pub(super) const INPUT: PresetFile = PresetFile {
	exclude: &[
		"*.md",
		".envrc",
		".gitattributes",
		".gitignore",
		"/.github/**",
		"/check.toml",
		"LICENSE*",
		"!**/benches/**",
		"!**/examples/**",
		"!**/src/**",
		"!**/tests/**",
	],
	include: &["**"],
	shebang: &[],
	text: false,
};

#[must_use]
pub fn cargo_code() -> FileRule {
	FileRule::new(&owned(INPUT.include), &owned(INPUT.exclude)).unwrap_or_default()
}

pub(super) fn cargo_command(tool: &PresetTool, input: &PresetInput<'_>) -> ToolCommand {
	let command = ToolTemplate::new(tool).command(input);
	ToolCommand {
		config_name_list: [owned(CONFIG), command.config_name_list].concat(),
		home_config_list: owned(HOME_CONFIG),
		outside_list: outside_list(input),
		..command
	}
}

pub(super) fn compiled(tool: &PresetTool, input: &PresetInput<'_>) -> Kind {
	let mut command = cargo_command(tool, input);
	command.compiles = true;
	command.argv.push(VARIANT_PLACEHOLDER.to_owned());
	Kind::Command(command)
}

fn coverage(input: &PresetInput<'_>) -> Result<CoverageRule, String> {
	Ok(CoverageRule {
		function: percentage(input, "function")?.unwrap_or(FULL_COVERAGE),
		line: percentage(input, "line")?.unwrap_or(FULL_COVERAGE),
		region: percentage(input, "region")?.unwrap_or(FULL_COVERAGE),
	})
}

pub(super) fn test(tool: &PresetTool, input: &PresetInput<'_>) -> Result<Kind, String> {
	let measures = tool
		.command
		.first()
		.is_some_and(|program| program == COVERAGE_PROGRAM);
	Ok(Kind::Test(TestRule {
		argument_list: input.argument.unwrap_or(&tool.argument).to_vec(),
		config: input.config.map(Path::to_path_buf),
		coverage: measures.then(|| coverage(input)).transpose()?,
		outside_list: outside_list(input),
		profile: text(input, "profile")?,
		program_list: Vec::new(),
	}))
}
