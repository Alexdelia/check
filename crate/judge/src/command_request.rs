use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::Path;

use capture::StepRunner;
use finding::ProjectFile;
use setting::{Check, ToolCommand};
use tokio::sync::Semaphore;
use verdict::{JudgeProgress, Subject, UnitEnd};

#[derive(Clone, Copy)]
pub struct CommandRequest<'request> {
	pub check: &'request Check,
	pub command: &'request ToolCommand,
	pub env_list: &'request [(OsString, OsString)],
	pub permit: &'request Semaphore,
	pub permit_count: usize,
	pub progress: &'request dyn Fn(JudgeProgress),
	pub project_file: &'request ProjectFile,
	pub root: &'request Path,
	pub scratch: &'request Path,
	pub settled: &'request dyn Fn(UnitEnd),
	pub step: &'request dyn StepRunner,
	pub subject_list: &'request [Subject],
}

impl Debug for CommandRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("CommandRequest")
			.field("check", &self.check.name)
			.field("command", &self.command.argv)
			.field("root", &self.root)
			.field("subject_list", &self.subject_list)
			.finish_non_exhaustive()
	}
}
