use std::ffi::OsString;

use environment::{Caller, PushVariable};
use hook::PushUpdate;

pub(crate) fn pushing_caller(
	caller: &Caller,
	update: &PushUpdate,
	remote: Option<&OsString>,
) -> Caller {
	let mut pushing = caller.clone();
	pushing.variable_map.extend(
		[
			(PushVariable::FromRef, update.remote_id.clone().into()),
			(PushVariable::LocalBranch, update.local_ref.clone().into()),
			(PushVariable::RemoteBranch, update.remote_ref.clone().into()),
			(
				PushVariable::RemoteName,
				remote.cloned().unwrap_or_default(),
			),
			(PushVariable::ToRef, update.local_id.clone().into()),
		]
		.map(|(variable, value): (PushVariable, OsString)| (variable.name().into(), value)),
	);
	pushing
}
