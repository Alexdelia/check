use std::io;
use std::path::Path;
use std::sync::Arc;

use tree::GitError;

pub(crate) fn at<Output>(
	path: &Path,
	work: impl FnOnce(&Path) -> io::Result<Output>,
) -> Result<Output, GitError> {
	work(path).map_err(|error| GitError::File {
		path: path.to_path_buf(),
		source: Arc::new(error),
	})
}
