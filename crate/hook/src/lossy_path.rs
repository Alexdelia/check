use std::path::Path;

use serde::Serializer;

pub(crate) fn lossy_path<S>(path: &Path, serializer: S) -> Result<S::Ok, S::Error>
where
	S: Serializer,
{
	serializer.collect_str(&path.display())
}
