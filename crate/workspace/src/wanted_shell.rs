use std::ffi::{OsStr, OsString};
use std::io;

use environment::{Caller, given_variable_list};
use setting::{ShellSetting, ShellSource};
use shell::{ShellOrigin, is_bookkeeping, is_of_program};

use crate::View;
use crate::shell_origin::shell_origin;
use crate::shell_source::shell_key;

#[derive(Debug)]
pub(crate) struct WantedShell<'setting> {
	pub given_list: Vec<(OsString, OsString)>,
	pub key: String,
	pub origin: ShellOrigin<'setting>,
}

impl<'setting> WantedShell<'setting> {
	pub(crate) const fn is_command(&self) -> bool {
		matches!(self.origin, ShellOrigin::Command(_))
	}

	pub(crate) fn of(
		view: &View<'_>,
		setting: &'setting ShellSetting,
		caller: &Caller,
	) -> io::Result<Option<Self>> {
		let Some(origin) = shell_origin(view, setting) else {
			return Ok(None);
		};
		let given_list = handed_variable_list(setting, caller);
		Ok(Some(Self {
			key: shell_key(view, setting, origin, &given_list)?,
			given_list,
			origin,
		}))
	}
}

pub(crate) fn handed_variable_list(
	setting: &ShellSetting,
	caller: &Caller,
) -> Vec<(OsString, OsString)> {
	let program = match &setting.source {
		Some(ShellSource::Command(word_list)) => word_list.first(),
		Some(ShellSource::Nix(_)) | None => None,
	};
	let is_named = |name: &OsStr| {
		setting
			.pass_env_list
			.iter()
			.any(|known| name == known.as_str())
	};
	given_variable_list(caller, &setting.pass_env_list, &|name| {
		program.is_some_and(|word| is_of_program(word, name))
	})
	.into_iter()
	.filter(|(name, _)| !is_bookkeeping(name) || is_named(name))
	.collect()
}
