use std::path::{Path, PathBuf};

use environment::Caller;

use crate::dev_shell::DevShell;
use crate::opener::Opener;
use crate::{
	Host, ListingSource, OpenError, OpenRequest, ProjectPlace, RepositoryFolder, TerminalFile,
	Workspace,
};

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
	let caller = known_caller(host, request, &repository, &place.root);
	let completed = Host {
		caller: &caller,
		..host.clone()
	};
	let listing_source = ListingSource::new(&repository, &place.root, host.caller);
	Opener {
		dev_shell: DevShell::new(
			&completed,
			&place,
			&repository,
			request.is_full,
			listing_source.clone(),
		),
		host: &completed,
		listing_source,
		place: &place,
		repository: &repository,
		request,
	}
	.opening()
}

fn known_caller(
	host: &Host<'_>,
	request: &OpenRequest,
	repository: &RepositoryFolder,
	root: &Path,
) -> Caller {
	if !host.has_terminal {
		return TerminalFile::completed(host.caller, repository, root);
	}
	if !request.setting.is_hook {
		let _: Option<()> = TerminalFile::of(host.caller).write(repository, root).ok();
	}
	host.caller.clone()
}
