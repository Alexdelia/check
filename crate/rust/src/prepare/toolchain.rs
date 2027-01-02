use std::ffi::OsString;
use std::fs;
use std::path::Path;

use capture::{LocalFuture, Step, StepEnd, StepRunner};

use crate::prepare::crate_set::call_with;

const FILE_LIST: [&str; 2] = ["rust-toolchain", "rust-toolchain.toml"];
const LABEL: &str = "toolchain";
const NO_INSTALL: (&str, &str) = ("RUSTUP_AUTO_INSTALL", "0");
const WITHOUT_NAME: &str = "required arguments were not provided";

#[derive(Clone, Copy, Debug)]
pub struct ToolchainRequest<'run> {
	pub directory: &'run Path,
	pub env_list: &'run [(OsString, OsString)],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ToolchainEnd {
	Installed,
	Refused(String),
	Stopped,
}

impl ToolchainRequest<'_> {
	#[must_use]
	pub fn names(&self, component: &str) -> bool {
		self.directory
			.ancestors()
			.flat_map(|folder| FILE_LIST.map(|name| folder.join(name)))
			.find_map(|path| fs::read_to_string(path).ok())
			.is_some_and(|text| text.contains(component))
	}
}

pub fn installed_toolchain<'run>(
	request: ToolchainRequest<'run>,
	step: &'run dyn StepRunner,
) -> LocalFuture<'run, ToolchainEnd> {
	Box::pin(async move {
		let install = ["toolchain", "install", "--no-self-update"];
		let end = ended(request, step, "rustup", &install).await;
		match &end {
			ToolchainEnd::Refused(text) if text.contains(WITHOUT_NAME) => {
				ended(request, step, "cargo", &["--version"]).await
			}
			ToolchainEnd::Installed | ToolchainEnd::Refused(_) | ToolchainEnd::Stopped => end,
		}
	})
}

pub fn lacking_component<'run>(
	request: ToolchainRequest<'run>,
	step: &'run dyn StepRunner,
	component: &'run str,
) -> LocalFuture<'run, bool> {
	let program = if component == "rustfmt" {
		"cargo-fmt"
	} else {
		"cargo-clippy"
	};
	Box::pin(async move {
		let call = call_with(request.directory, program, request.env_list)
			.env(NO_INSTALL.0, NO_INSTALL.1)
			.argument("--version");
		match step.run(Step::new("component", call)).await {
			StepEnd::Ran(captured) => captured.error_text().contains("is not installed for the"),
			StepEnd::NotStarted(_) | StepEnd::Stopped | StepEnd::TimedOut(_) => false,
		}
	})
}

fn cause(text: &str) -> String {
	text.lines()
		.map(str::trim)
		.rfind(|line| !line.is_empty())
		.map_or("rustup gave no reason", |line| {
			line.strip_prefix("error: ").unwrap_or(line)
		})
		.to_owned()
}

fn ended<'run>(
	request: ToolchainRequest<'run>,
	step: &'run dyn StepRunner,
	program: &'run str,
	argument_list: &'run [&'run str],
) -> LocalFuture<'run, ToolchainEnd> {
	let call = call_with(request.directory, program, request.env_list).argument_list(argument_list);
	Box::pin(async move {
		match step.run(Step::new(LABEL, call)).await {
			StepEnd::NotStarted(cause) => ToolchainEnd::Refused(format!("{program}: {cause}")),
			StepEnd::Ran(captured) if captured.passed() => ToolchainEnd::Installed,
			StepEnd::Ran(captured) => {
				let text = captured.error_text();
				ToolchainEnd::Refused(if text.contains(WITHOUT_NAME) {
					text
				} else {
					cause(&text)
				})
			}
			StepEnd::Stopped => ToolchainEnd::Stopped,
			StepEnd::TimedOut(_) => ToolchainEnd::Refused("no answer in time".to_owned()),
		}
	})
}
