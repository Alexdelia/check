use crate::RunRequest;
use crate::opened::{Opened, ProjectSource};
use crate::ref_name::RefName;

pub(crate) struct SessionPart<'run> {
	pub opened: Opened,
	pub ref_name: RefName<'run>,
	pub request: &'run RunRequest,
	pub source: ProjectSource,
}
