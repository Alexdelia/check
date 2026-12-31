use std::path::{Path, PathBuf};

const LIBRARY: &str = "lib";
const NODE_FOLDER: &str = "node_modules";
const NODE_MANIFEST: &str = "package.json";
const PYTHON: &[u8] = b"python";

pub(crate) fn node_manifest(real: &Path) -> Option<PathBuf> {
	real.ancestors()
		.skip(1)
		.take_while(|folder| folder.iter().any(|name| name == NODE_FOLDER))
		.map(|folder| folder.join(NODE_MANIFEST))
		.find(|path| path.is_file())
}

pub(crate) fn python_library(first_line: &[u8], real: &Path) -> Option<PathBuf> {
	first_line
		.windows(PYTHON.len())
		.any(|window| window == PYTHON)
		.then(|| real.ancestors().nth(2))
		.flatten()
		.map(|root| root.join(LIBRARY))
}
