use std::path::PathBuf;

use crate::dev_shell::DevShell;
use crate::opener::Opener;
use crate::{Host, ListingSource, OpenError, OpenRequest, ProjectPlace, Workspace};

#[derive(Debug)]
pub enum Opening {
	Pinned(PinnedOpening),
	Ready(Box<Workspace>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedOpening {
	pub named_by_variable: Option<PathBuf>,
	pub program: PathBuf,
}

pub fn open(host: &Host<'_>, request: &OpenRequest) -> Result<Opening, OpenError> {
	let place = ProjectPlace::find(host.capture, &host.caller.directory, &request.setting)?;
	let repository = host.cache.repository(place.common_dir());
	Opener {
		dev_shell: DevShell::new(host, &place, &repository),
		host,
		listing_source: ListingSource::new(&repository, &place.root, host.caller),
		place: &place,
		repository: &repository,
		request,
	}
	.opening()
}
