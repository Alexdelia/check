use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::Path;

use capture::StepRunner;
use setting::{Check, ToolFormat};
use tokio::sync::Semaphore;
use verdict::{JudgeProgress, Subject, UnitEnd};

use crate::{Companion, Reader};

#[derive(Clone, Copy)]
pub struct FormatRequest<'request> {
	pub check: &'request Check,
	pub companion_list: &'request [Companion],
	pub env_list: &'request [(OsString, OsString)],
	pub format: &'request ToolFormat,
	pub permit: &'request Semaphore,
	pub permit_count: usize,
	pub progress: &'request dyn Fn(JudgeProgress),
	pub reader: &'request Reader,
	pub root: &'request Path,
	pub scratch: &'request Path,
	pub settled: &'request dyn Fn(UnitEnd),
	pub step: &'request dyn StepRunner,
	pub subject_list: &'request [Subject],
}

impl Debug for FormatRequest<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("FormatRequest")
			.field("check", &self.check.name)
			.field("format", &self.format.argv)
			.field("root", &self.root)
			.field("subject_list", &self.subject_list)
			.finish_non_exhaustive()
	}
}
