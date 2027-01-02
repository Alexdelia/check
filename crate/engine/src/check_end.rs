use std::io;
use std::path::PathBuf;
use std::time::Duration;

use finding::{Finding, LeftOut};
use plan::SkipReason;
use verdict::{Breakage, Failure, Remark, SharedEnd, SharedState};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Origin {
	#[default]
	Run,
	Shared,
	Stored,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Verdict {
	Broken(Breakage),
	Failed,
	NotRun(String),
	Passed,
	Skipped(SkipReason),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Warning {
	pub help: Option<String>,
	pub message: String,
	pub names_check: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CheckEnd {
	pub duration: Duration,
	pub finding_list: Vec<Finding>,
	pub is_refused: bool,
	pub is_unprepared: bool,
	pub left_out: LeftOut,
	pub log: Option<PathBuf>,
	pub log_head: String,
	pub note: Option<String>,
	pub old: usize,
	pub origin: Origin,
	pub shows_stored: bool,
	pub text: String,
	pub verdict: Verdict,
	pub warning_list: Vec<Warning>,
	pub withheld_list: Vec<String>,
}

impl CheckEnd {
	pub(crate) const fn broken(message: String) -> Self {
		Self::new(Verdict::Broken(Breakage {
			help: None,
			message,
			missing_program: None,
		}))
	}

	pub(crate) const fn is_failure(&self) -> bool {
		matches!(self.verdict, Verdict::Broken(_) | Verdict::Failed)
	}

	pub(crate) const fn is_missing_program(&self) -> bool {
		matches!(&self.verdict, Verdict::Broken(breakage) if breakage.missing_program.is_some())
	}

	pub(crate) const fn is_not_run(&self) -> bool {
		matches!(self.verdict, Verdict::NotRun(_))
	}

	pub(crate) fn judged(failure_list: &[Failure]) -> Self {
		Self {
			finding_list: failure_list
				.iter()
				.flat_map(|failure| failure.finding_list.iter().cloned())
				.collect(),
			left_out: left_out_of(failure_list),
			text: joined(failure_list.iter().map(|failure| failure.text.as_str())),
			..Self::new(if failure_list.is_empty() {
				Verdict::Passed
			} else {
				Verdict::Failed
			})
		}
	}

	pub(crate) const fn new(verdict: Verdict) -> Self {
		Self {
			duration: Duration::ZERO,
			finding_list: Vec::new(),
			is_refused: false,
			is_unprepared: false,
			left_out: LeftOut::NOTHING,
			log: None,
			log_head: String::new(),
			note: None,
			old: 0,
			origin: Origin::Run,
			shows_stored: false,
			text: String::new(),
			verdict,
			warning_list: Vec::new(),
			withheld_list: Vec::new(),
		}
	}

	pub(crate) fn not_run(reason: &str) -> Self {
		Self::new(Verdict::NotRun(reason.to_owned()))
	}

	pub(crate) fn refused(message: String) -> Self {
		Self {
			is_refused: true,
			..Self::broken(message)
		}
	}

	pub(crate) fn stored(failure_list: &[Failure]) -> Self {
		Self {
			origin: Origin::Stored,
			..Self::judged(failure_list)
		}
	}

	pub(crate) fn unprepared(reason: &str) -> Self {
		Self {
			is_unprepared: true,
			..Self::not_run(reason)
		}
	}
}

impl From<SharedEnd> for CheckEnd {
	fn from(end: SharedEnd) -> Self {
		let base = match end.state {
			SharedState::Broken(message) => Self::broken(message),
			SharedState::Failed => Self::new(Verdict::Failed),
			SharedState::Passed => Self::new(Verdict::Passed),
		};
		Self {
			finding_list: end.finding_list,
			left_out: end.left_out,
			origin: Origin::Shared,
			text: end.text,
			..base
		}
	}
}

impl From<&Remark> for Warning {
	fn from(remark: &Remark) -> Self {
		Self {
			help: remark.help.clone(),
			message: remark.message.clone(),
			names_check: true,
		}
	}
}

impl Warning {
	pub(crate) fn named(&self, name: &str) -> String {
		if self.names_check {
			self.message.clone()
		} else {
			format!("{name}: {message}", message = self.message)
		}
	}

	pub(crate) const fn new(message: String) -> Self {
		Self {
			help: None,
			message,
			names_check: false,
		}
	}

	pub(crate) fn unwritable(error: &io::Error) -> Self {
		Self {
			help: Some("set CHECK_CACHE_DIR to a folder you can write".to_owned()),
			message: format!(
				"cannot write in the cache folder, nothing is stored or shared with another run: {error}"
			),
			names_check: false,
		}
	}
}

pub(crate) fn left_out_of<'failure>(
	failure_list: impl IntoIterator<Item = &'failure Failure>,
) -> LeftOut {
	failure_list
		.into_iter()
		.fold(LeftOut::default(), |sum, failure| {
			sum.with(failure.left_out)
		})
}

pub(crate) fn joined<'text, L>(text_list: L) -> String
where
	L: IntoIterator<Item = &'text str>,
{
	text_list
		.into_iter()
		.filter(|text| !text.is_empty())
		.collect::<Vec<_>>()
		.join("\n")
}
