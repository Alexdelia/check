use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use capture::Call;

use crate::place::Place;
use crate::runner::{Ended, Runner};
use crate::trouble::Attempt;

#[derive(Clone, Copy)]
pub(crate) struct Git<'run> {
	pub place: &'run Place,
	pub runner: Runner<'run>,
}

impl Git<'_> {
	pub(crate) fn byte_list(&self, argument_list: &[&str]) -> Attempt<Vec<u8>> {
		self.runner
			.must(&self.call(argument_list))
			.map(|ended| ended.output)
	}

	pub(crate) fn call(&self, argument_list: &[&str]) -> Call {
		self.place.git().argument_list(argument_list)
	}

	pub(crate) fn is_done(&self, argument_list: &[&str]) -> Attempt<bool> {
		self.runner
			.run(&self.call(argument_list))
			.map(|ended| ended.passed())
	}

	pub(crate) fn on_path_list(
		&self,
		argument_list: &[&str],
		path_list: &[PathBuf],
	) -> Attempt<()> {
		if path_list.is_empty() {
			return Ok(());
		}
		let call = self
			.call(argument_list)
			.argument_list(["--pathspec-from-file=-", "--pathspec-file-nul"])
			.with_stdin(nul_joined(path_list));
		self.runner.must(&call).map(|_: Ended| ())
	}

	pub(crate) fn path_list(&self, argument_list: &[&str]) -> Attempt<Vec<PathBuf>> {
		Ok(self
			.byte_list(argument_list)?
			.split(|byte| *byte == 0)
			.filter(|name| !name.is_empty())
			.map(|name| PathBuf::from(OsString::from_vec(name.to_vec())))
			.collect())
	}

	pub(crate) fn run(&self, argument_list: &[&str]) -> Attempt<()> {
		self.byte_list(argument_list).map(|_: Vec<u8>| ())
	}

	pub(crate) fn text(&self, argument_list: &[&str]) -> Attempt<String> {
		Ok(String::from_utf8_lossy(&self.byte_list(argument_list)?)
			.trim()
			.to_owned())
	}
}

fn nul_joined(path_list: &[PathBuf]) -> Vec<u8> {
	path_list
		.iter()
		.flat_map(|path| {
			let mut name = path.clone().into_os_string().into_vec();
			name.push(0);
			name
		})
		.collect()
}
