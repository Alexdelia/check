use std::ffi::OsString;

use app::{Context, Exit};
use ui::OutputOption;

use crate::{EngineHost, RunRequest};

pub fn run(
	_host: &EngineHost<'_>,
	_request: &RunRequest,
	_argument_list: &[OsString],
	_option: OutputOption,
	_context: Context<'_>,
) -> Exit {
	todo!()
}
