use serde::{Deserialize, Serialize};

use crate::change::Change;

const INTERRUPTED_LIST: [i32; 2] = [130, 143];
const KILLED: i32 = 137;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StepKind {
	Add,
	ByHand,
	Editor,
	Ignored,
	Mode,
	Move,
	Mutant,
	NextCommit,
	Remove,
	SameSize,
	Setting,
	Several,
	Start,
	Touch,
	Undo(usize),
	UndoAll,
	Visit,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Question {
	Commit,
	Full,
	Staged,
	Touched,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StopSignal {
	Interrupt,
	Kill,
	Terminate,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct DuringEdit {
	#[serde(default)]
	pub change_list: Vec<Change>,
	pub percent: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Stopped {
	pub percent: u32,
	pub signal: StopSignal,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Disturbance {
	Again,
	Beside(usize),
	Edit(DuringEdit),
	Nothing,
	Stop(Stopped),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Step {
	pub change_list: Vec<Change>,
	pub disturbance: Disturbance,
	pub kind: StepKind,
	pub note: Option<String>,
	pub number: u64,
	pub question: Question,
	pub what: String,
}

impl Question {
	pub(crate) const fn is_of_index(self) -> bool {
		matches!(self, Self::Commit | Self::Staged)
	}

	pub(crate) const fn option_list(self) -> &'static [&'static str] {
		match self {
			Self::Commit | Self::Staged => &["--staged", "--json"],
			Self::Full => &["--full", "--json"],
			Self::Touched => &["--json"],
		}
	}

	pub(crate) const fn text(self) -> &'static str {
		match self {
			Self::Commit => "git commit",
			Self::Full => "check --full",
			Self::Staged => "check --staged",
			Self::Touched => "check",
		}
	}
}

impl StepKind {
	pub(crate) const fn text(self) -> &'static str {
		match self {
			Self::Add => "add",
			Self::ByHand => "by hand",
			Self::Editor => "editor",
			Self::Ignored => "ignored input",
			Self::Mode => "mode",
			Self::Move => "move",
			Self::Mutant => "mutant",
			Self::NextCommit => "next commit",
			Self::Remove => "remove",
			Self::SameSize => "same size, old time",
			Self::Setting => "setting",
			Self::Several => "several files",
			Self::Start => "start",
			Self::Touch => "new time",
			Self::Undo(_) => "undo",
			Self::UndoAll => "undo all",
			Self::Visit => "other commit and back",
		}
	}
}

impl Disturbance {
	pub(crate) const fn text(&self) -> Option<&'static str> {
		match self {
			Self::Again => Some("asked twice"),
			Self::Beside(_) => Some("several at once"),
			Self::Edit(_) => Some("edit during the run"),
			Self::Nothing => None,
			Self::Stop(stopped) => Some(match stopped.signal {
				StopSignal::Interrupt => "SIGINT before",
				StopSignal::Kill => "SIGKILL before",
				StopSignal::Terminate => "SIGTERM before",
			}),
		}
	}
}

impl StopSignal {
	pub(crate) fn is_end(self, code: Option<i32>) -> bool {
		code.is_some_and(|known| match self {
			Self::Interrupt | Self::Terminate => INTERRUPTED_LIST.contains(&known),
			Self::Kill => known == KILLED,
		})
	}

	pub(crate) const fn text(self) -> &'static str {
		match self {
			Self::Interrupt => "SIGINT",
			Self::Kill => "SIGKILL",
			Self::Terminate => "SIGTERM",
		}
	}
}
