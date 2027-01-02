use std::ffi::{OsStr, OsString};

use environment::{Caller, PushVariable};
use hook::PushUpdate;
use tree::{Git, GitError, pushed_start};

#[derive(Clone, Copy)]
pub(crate) struct Push<'run> {
	pub caller: &'run Caller,
	pub git: Option<&'run Git<'run>>,
	pub remote: &'run OsStr,
	pub url: &'run OsStr,
}

impl Push<'_> {
	pub(crate) fn caller_of(self, update: &PushUpdate) -> Result<Caller, GitError> {
		let mut pushing = self.caller.clone();
		for variable in [PushVariable::FromRef, PushVariable::ToRef] {
			drop(pushing.variable_map.remove(OsStr::new(variable.name())));
		}
		let given_list: [(PushVariable, OsString); 4] = [
			(PushVariable::LocalBranch, update.local_ref.clone().into()),
			(PushVariable::RemoteBranch, update.remote_ref.clone().into()),
			(PushVariable::RemoteName, self.remote.to_owned()),
			(PushVariable::RemoteUrl, self.url.to_owned()),
		];
		let range_list = self.start(update)?.map(|start| {
			[
				(PushVariable::FromRef, OsString::from(start)),
				(PushVariable::ToRef, update.local_id.clone().into()),
			]
		});
		pushing.variable_map.extend(
			given_list
				.into_iter()
				.chain(range_list.into_iter().flatten())
				.map(|(variable, value)| (variable.name().into(), value)),
		);
		Ok(pushing)
	}

	fn start(self, update: &PushUpdate) -> Result<Option<String>, GitError> {
		let known = (!update.is_new()).then_some(update.remote_id.as_str());
		self.git.map_or(Ok(None), |git| {
			pushed_start(git, self.remote, &update.local_id, known)
		})
	}
}
