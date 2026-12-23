use std::path::PathBuf;

use crate::{Host, OpenError, OpenRequest, Workspace};

#[derive(Debug)]
pub enum Opening {
	Pinned(PathBuf),
	Ready(Box<Workspace>),
}

pub fn open(_host: &Host<'_>, _request: &OpenRequest) -> Result<Opening, OpenError> {
	unimplemented!()
}
