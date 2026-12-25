use std::path::Path;

use setting::{Check, Kind, ToolCommand, load};

pub(crate) fn check_of(text: &str) -> Check {
	let project = load(Path::new("check.toml"), &|path| {
		Ok((path == Path::new("check.toml")).then(|| text.to_owned()))
	})
	.unwrap_or_else(|error| panic!("{error:?}"));
	project.check_list.into_iter().next().unwrap()
}

pub(crate) fn command_of(check: &Check) -> ToolCommand {
	let Kind::Command(command) = &check.kind else {
		panic!("{kind:?}", kind = check.kind);
	};
	command.clone()
}
