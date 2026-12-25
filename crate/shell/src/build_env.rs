use std::ffi::OsString;
use std::path::{self, Path};

use capture::Capture;

use crate::shell_build::ShellBuild;
use crate::store_path::STORE;
use crate::{ShellEnv, ShellError, ShellRequest};

pub fn build_env(
	capture: &dyn Capture,
	request: &ShellRequest<'_>,
	caller: &dyn Fn(&str) -> Option<OsString>,
	current_key: &dyn Fn(&Path) -> Option<String>,
) -> Result<ShellEnv, ShellError> {
	let directory = path::absolute(request.directory)
		.map_err(|error| ShellError::at(request.directory, error))?;
	ShellBuild {
		caller,
		capture,
		current_key,
		request: &ShellRequest {
			directory: &directory,
			..*request
		},
		store: Path::new(STORE),
	}
	.env()
}
