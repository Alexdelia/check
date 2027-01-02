use std::ffi::OsString;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct ProgramStart<'start> {
	pub argument_list: &'start [OsString],
	pub parent: u32,
	pub process: u32,
}

pub type StartRule = Arc<dyn Fn(&ProgramStart<'_>) -> bool + Send + Sync>;
