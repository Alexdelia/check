use crate::ShellError;

#[derive(Debug)]
pub(crate) struct BuildFailure {
	pub error: ShellError,
	pub is_of_definition: bool,
}

impl From<ShellError> for BuildFailure {
	fn from(error: ShellError) -> Self {
		Self {
			error,
			is_of_definition: false,
		}
	}
}
