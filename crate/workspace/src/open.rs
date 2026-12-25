use std::path::PathBuf;

use crate::dev_shell::DevShell;
use crate::opener::Opener;
use crate::project_place::ProjectPlace;
use crate::{Host, OpenError, OpenRequest, Workspace};

#[derive(Debug)]
pub enum Opening {
	Pinned(PathBuf),
	Ready(Box<Workspace>),
}

pub fn open(host: &Host<'_>, request: &OpenRequest) -> Result<Opening, OpenError> {
	let place = ProjectPlace::find(host)?;
	let repository = host.cache.repository(place.common_dir());
	Opener {
		dev_shell: DevShell::new(host, &place, &repository),
		host,
		place: &place,
		repository: &repository,
		request,
	}
	.opening()
}
