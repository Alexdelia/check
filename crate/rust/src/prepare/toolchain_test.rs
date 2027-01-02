use std::fs;
use std::path::Path;

use futures::FutureExt as _;
use tempfile::TempDir;

use crate::test_support::{AnswerStep, ran, ran_with};
use crate::{ToolchainEnd, ToolchainRequest, installed_toolchain, lacking_component};

fn request() -> ToolchainRequest<'static> {
	ToolchainRequest {
		directory: Path::new("/work"),
		env_list: &[],
	}
}

#[test]
fn old_rustup_installs_through_cargo() {
	let step = AnswerStep::new(|_, call| {
		if call.argv().first().is_some_and(|name| *name == "rustup") {
			ran_with(
				1,
				"",
				"error: the following required arguments were not provided:\n  <toolchain>...\n\nFor more information, try '--help'.",
			)
		} else {
			ran("cargo 1.85.0")
		}
	});

	assert_eq!(
		installed_toolchain(request(), &step)
			.now_or_never()
			.unwrap(),
		ToolchainEnd::Installed
	);
	assert_eq!(
		step.argument_list(),
		[
			vec!["rustup", "toolchain", "install", "--no-self-update"],
			vec!["cargo", "--version"],
		]
	);
}

#[test]
fn failed_install_tells_the_last_line() {
	let step = AnswerStep::new(|_, _| {
		ran_with(
			1,
			"",
			"info: syncing\nerror: could not download file\n  error sending request\n",
		)
	});

	assert_eq!(
		installed_toolchain(request(), &step)
			.now_or_never()
			.unwrap(),
		ToolchainEnd::Refused("error sending request".to_owned())
	);
}

#[test]
fn absent_component_is_asked_for_without_an_install() {
	let step = AnswerStep::new(|_, _| {
		ran_with(
			1,
			"",
			"error: 'cargo-clippy' is not installed for the toolchain '1.85.0'.",
		)
	});

	assert!(
		lacking_component(request(), &step, "clippy")
			.now_or_never()
			.unwrap()
	);
	assert_eq!(step.env(0, "RUSTUP_AUTO_INSTALL").as_deref(), Some("0"));
}

#[test]
fn component_is_named_by_the_nearest_toolchain_file() {
	let folder = TempDir::new().unwrap();
	let inside = folder.path().join("crate");
	fs::create_dir_all(&inside).unwrap();
	fs::write(
		folder.path().join("rust-toolchain.toml"),
		"[toolchain]\ncomponents = [\"clippy\"]\n",
	)
	.unwrap();
	let wanted = ToolchainRequest {
		directory: &inside,
		env_list: &[],
	};

	assert!(wanted.names("clippy"));
	assert!(!wanted.names("rustfmt"));
}
