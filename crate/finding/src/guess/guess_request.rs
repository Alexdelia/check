use std::path::Path;

use crate::ProjectFile;

#[derive(Clone, Copy, Debug)]
pub struct GuessRequest<'run> {
	pub folder: &'run Path,
	pub project_file: &'run ProjectFile,
	pub root: &'run Path,
}
