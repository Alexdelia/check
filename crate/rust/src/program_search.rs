use std::env;
use std::path::PathBuf;

use crate::TestRequest;

const SEARCH_VARIABLE: &str = "PATH";

pub(crate) fn program_on_path(request: &TestRequest<'_>, name: &str) -> Option<PathBuf> {
	env::split_paths(request.variable(SEARCH_VARIABLE)?)
		.map(|directory| directory.join(name))
		.find(|path| path.is_file())
}
