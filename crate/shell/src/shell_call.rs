use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

use capture::Call;

use crate::environment_word::ENVIRONMENT_WORD;
use crate::flake_attribute::flake_attribute;
use crate::git_folder::is_git;
use crate::key_file::KeyFile;
use crate::work_folder::WorkFolder;
use crate::{ShellOrigin, ShellRequest};

pub(crate) const TEMPORARY_VARIABLE: &str = "TMPDIR";

const FEATURE: &str = "nix-command flakes";

#[derive(Clone, Copy)]
pub(crate) struct ShellCall<'call> {
	pub handed: &'call BTreeMap<OsString, OsString>,
	pub program: &'call Path,
	pub request: &'call ShellRequest<'call>,
	pub work: &'call WorkFolder,
}

impl ShellCall<'_> {
	pub(crate) fn call(&self, is_old_name: bool) -> Call {
		let work = self.work;
		let call = Call::new(self.program, self.request.root)
			.argument(ENVIRONMENT_WORD)
			.argument_list([work.output(), work.error()])
			.argument_list(self.word_list(is_old_name))
			.argument(self.program)
			.argument(ENVIRONMENT_WORD)
			.argument(work.environment())
			.env_clear()
			.env(TEMPORARY_VARIABLE, work.temporary());
		self.handed
			.iter()
			.fold(call, |extended, (name, value)| extended.env(name, value))
	}

	fn flake_reference(&self, is_old_name: bool) -> String {
		let folder = if is_git(self.request.root) {
			"."
		} else {
			"path:."
		};
		let attribute = flake_attribute(self.request.origin.attribute(), is_old_name);
		format!("{folder}#{attribute}")
	}

	fn nix_word_list(&self, named: Vec<OsString>) -> Vec<OsString> {
		["nix", "--extra-experimental-features", FEATURE, "develop"]
			.map(OsString::from)
			.into_iter()
			.chain(named)
			.chain([
				OsString::from("--profile"),
				KeyFile::of(self.request).profile().into_os_string(),
				OsString::from("--command"),
			])
			.collect()
	}

	fn word_list(&self, is_old_name: bool) -> Vec<OsString> {
		match self.request.origin {
			ShellOrigin::Command(word_list) => word_list.iter().map(OsString::from).collect(),
			ShellOrigin::Flake(_) => self.nix_word_list(vec![
				self.flake_reference(is_old_name).into(),
				"--no-update-lock-file".into(),
			]),
			ShellOrigin::NixFile(attribute, file) => self.nix_word_list(
				[
					OsString::from("--file"),
					Path::new(".").join(file).into_os_string(),
				]
				.into_iter()
				.chain(attribute.map(OsString::from))
				.collect(),
			),
		}
	}
}
