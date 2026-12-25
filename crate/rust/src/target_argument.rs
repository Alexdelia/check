use std::ffi::OsString;
use std::path::Path;

pub(crate) fn target_argument_list(target_dir: &Path) -> Vec<OsString> {
	let build_folder = target_dir
		.to_str()
		.and_then(|folder| serde_json::to_string(folder).ok())
		.map(|folder| {
			[
				"--config".into(),
				format!("build.build-dir={folder}").into(),
			]
		});
	["--target-dir".into(), target_dir.into()]
		.into_iter()
		.chain(build_folder.into_iter().flatten())
		.collect()
}
