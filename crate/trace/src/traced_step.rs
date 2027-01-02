use std::fmt::{self, Debug, Formatter};
use std::path::Path;

use capture::{LocalFuture, Step, StepEnd};

use crate::{Changed, Part, StartRule};

pub trait TracedStep {
	fn run_in_parts<'run>(&'run self, step: PartStep<'run>) -> LocalFuture<'run, PartedEnd>;
}

pub struct PartStep<'step> {
	pub document_folder: Option<&'step Path>,
	pub start_rule: Option<StartRule>,
	pub step: Step<'step>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartedEnd {
	pub changed_list: Vec<Changed>,
	pub end: StepEnd,
	pub part_list: Vec<Part>,
}

impl Debug for PartStep<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("PartStep")
			.field("document_folder", &self.document_folder)
			.field("step", &self.step)
			.finish_non_exhaustive()
	}
}
