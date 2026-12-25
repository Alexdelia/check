use std::path::Path;

use finding::Parser;

use crate::preset::cargo_reach::{build_reach, example_reach, test_reach};
use crate::preset::clippy::clippy;
use crate::preset::option_value::{percentage, text};
use crate::preset::outline::{every_file, per_project};
use crate::preset::outside_package::outside_list;
use crate::preset::tool_argv::{ToolArgv, owned};
use crate::{
	CoverageRule, FileRule, Kind, Preset, PresetFile, PresetInput, TestRule, ToolCommand,
	VARIANT_PLACEHOLDER,
};

pub(super) const CARGO_CONFIG: &[&str] = &[
	".cargo/config",
	".cargo/config.toml",
	"rust-toolchain",
	"rust-toolchain.toml",
];
const COMPILE_SLOT: u32 = 4;
const CRATE_ERROR_EXIT: i32 = 101;
const ENV: &[&str] = &[
	"AR",
	"BINDGEN_EXTRA_CLANG_ARGS",
	"CARGO_BUILD_RUSTDOCFLAGS",
	"CARGO_BUILD_RUSTFLAGS",
	"CARGO_BUILD_TARGET",
	"CARGO_ENCODED_RUSTDOCFLAGS",
	"CARGO_ENCODED_RUSTFLAGS",
	"CARGO_PROFILE_*",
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
pub(super) const HOME_CONFIG: &[&str] = &[".cargo/config", ".cargo/config.toml"];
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
	..every_file(false)
};
const LANE: &str = "cargo";
pub(super) const MANIFEST: &[&str] = &["/Cargo.toml"];
const NEXTEST_CONFIG: &[&str] = &["nextest.toml"];
const NEXTEST_CONFIG_PLACE: &[&str] = &["/.config/nextest.toml"];
const WORKSPACE: &[&str] = &["--workspace"];

pub(super) const PRESET_LIST: &[Preset] = &[
	Preset {
		detect: MANIFEST,
		option: &["lint"],
		program: Some("cargo"),
		..compiled("clippy", "Rust lint", clippy)
	},
	Preset {
		config_detect: NEXTEST_CONFIG,
		config_place: NEXTEST_CONFIG_PLACE,
		detect: MANIFEST,
		option: &["profile"],
		program: Some("cargo-nextest"),
		reach: test_reach,
		..compiled("test", "Rust tests", |input| test(input).map(Kind::Test))
	},
	Preset {
		option: &["function", "line", "profile", "region"],
		program: Some("cargo-llvm-cov"),
		reach: test_reach,
		..compiled("coverage", "Rust tests and their coverage", coverage)
	},
	Preset {
		program: Some("cargo"),
		reach: example_reach,
		..compiled("doctest", "examples of the Rust documentation", |input| {
			Ok(Kind::Command(doctest(input)))
		})
	},
	Preset {
		program: Some("cargo"),
		..compiled(
			"rustdoc",
			"Rust documentation builds without warning",
			|input| Ok(Kind::Command(rustdoc(input))),
		)
	},
];

pub(super) fn cargo_command(argv: Vec<String>, program_list: &[&str]) -> ToolCommand {
	ToolCommand {
		argv,
		config_name_list: owned(CARGO_CONFIG),
		finding_exit_list: vec![CRATE_ERROR_EXIT],
		home_config_list: owned(HOME_CONFIG),
		parser: Parser::Cargo,
		pass_exit_list: vec![0],
		program_list: owned(program_list),
		warning_fails: true,
		..ToolCommand::default()
	}
}

const fn compiled(
	name: &'static str,
	description: &'static str,
	build: fn(&PresetInput<'_>) -> Result<Kind, String>,
) -> Preset {
	Preset {
		env: ENV,
		file: INPUT,
		lane: Some(LANE),
		reach: build_reach,
		slot: Some(COMPILE_SLOT),
		..per_project(name, description, build)
	}
}

#[must_use]
pub fn cargo_code() -> FileRule {
	FileRule::new(&owned(INPUT.include), &owned(INPUT.exclude)).unwrap_or_default()
}

fn coverage(input: &PresetInput<'_>) -> Result<Kind, String> {
	Ok(Kind::Test(TestRule {
		coverage: Some(CoverageRule {
			function: percentage(input, "function")?.unwrap_or(FULL_COVERAGE),
			line: percentage(input, "line")?.unwrap_or(FULL_COVERAGE),
			region: percentage(input, "region")?.unwrap_or(FULL_COVERAGE),
		}),
		..test(input)?
	}))
}

fn doctest(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		compiles: true,
		outside_list: outside_list(input),
		parser: Parser::Doctest,
		warning_fails: false,
		..cargo_command(
			ToolArgv::new(input, &["cargo", "test", "--doc", "--locked"])
				.argument(WORKSPACE)
				.with(&[VARIANT_PLACEHOLDER])
				.done(),
			&["rustc", "rustdoc"],
		)
	}
}

fn rustdoc(input: &PresetInput<'_>) -> ToolCommand {
	ToolCommand {
		compiles: true,
		outside_list: outside_list(input),
		..cargo_command(
			ToolArgv::new(
				input,
				&[
					"cargo",
					"doc",
					"--no-deps",
					"--locked",
					"--message-format=json",
				],
			)
			.argument(WORKSPACE)
			.with(&[VARIANT_PLACEHOLDER])
			.done(),
			&["rustc", "rustdoc"],
		)
	}
}

fn test(input: &PresetInput<'_>) -> Result<TestRule, String> {
	Ok(TestRule {
		argument_list: input
			.argument
			.map_or_else(|| owned(WORKSPACE), <[String]>::to_vec),
		config: input.config.map(Path::to_path_buf),
		coverage: None,
		outside_list: outside_list(input),
		profile: text(input, "profile")?,
		program_list: Vec::new(),
	})
}
