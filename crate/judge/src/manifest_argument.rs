use std::path::Path;

use verdict::Breakage;

use crate::breakage::broken;

const MANIFEST: &str = "Cargo.toml";
const MANIFEST_ARGUMENT: &str = "--manifest-path";

pub(crate) fn argument_list(
	argument_list: &[String],
	directory: &Path,
) -> Result<Vec<String>, Breakage> {
	let is_root = directory.components().next().is_none();
	let has_manifest = argument_list
		.iter()
		.any(|argument| argument.starts_with(MANIFEST_ARGUMENT));
	if is_root || has_manifest {
		return Ok(argument_list.to_vec());
	}
	let manifest = directory.join(MANIFEST);
	let Some(path) = manifest.to_str() else {
		return Err(broken(format!(
			"cannot test in {folder}: its name is not UTF-8",
			folder = directory.display()
		)));
	};
	Ok([MANIFEST_ARGUMENT, path]
		.map(str::to_owned)
		.into_iter()
		.chain(argument_list.iter().cloned())
		.collect())
}
