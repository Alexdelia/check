use std::ffi::OsString;
use std::io;

use environment::{Caller, given_variable_list};
use setting::ShellSetting;
use shell::{ShellOrigin, is_of_program};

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
		let program = match origin {
			ShellOrigin::Command(word_list) => word_list.first(),
			ShellOrigin::Flake(_) | ShellOrigin::NixFile(..) => None,
		};
		let given_list = given_variable_list(caller, &setting.pass_env_list, &|name| {
			program.is_some_and(|word| is_of_program(word, name))
		});
		Ok(Some(Self {
			key: shell_key(view, setting, origin, &given_list)?,
			given_list,
			origin,
		}))
	}
}
