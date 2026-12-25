use std::ffi::OsString;

use app::{Context, Exit};
use hook::HookEvent;
use ui::OutputOption;

use crate::EngineHost;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookRequest {
	pub argument_list: Vec<OsString>,
	pub event: HookEvent,
	pub stdin: Vec<u8>,
}

pub fn run_hook(
	_host: &EngineHost<'_>,
	_request: &HookRequest,
	_argument_list: &[OsString],
	_option: OutputOption,
	_context: Context<'_>,
) -> Exit {
	todo!()
}
