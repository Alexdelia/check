use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;

use capture::Call;

use crate::command_line::argument_list;
use crate::file_name::FileName;
use crate::judged_file::JudgedFile;

pub(crate) fn tool_call(
	template: &[String],
	root: &Path,
	folder: &Path,
	batch: &[Arc<JudgedFile>],
) -> Call {
	let name_list: Vec<FileName> = batch
		.iter()
		.map(|file| FileName::new(root, folder, &file.path))
		.collect();
	let mut argv = argument_list(template, root, &name_list).into_iter();
	let program: OsString = argv.next().unwrap_or_default();
	Call::new(program, root.join(folder)).argument_list(argv)
}
