use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DifferenceKind {
	BrokenTool,
	ChangedDuring,
	Contradiction,
	Damage,
	EndlessPass,
	FalseFail,
	FalseTest,
	FlakyTruth,
	MissedTest,
	NoAnswer,
	NoPlain,
	NoRoom,
	NoVerdict,
	RedBase,
	Refused,
	StaleTruth,
	Unsteady,
	WrongPass,
}

impl DifferenceKind {
	pub(crate) const fn is_about_check(self) -> bool {
		!matches!(
			self,
			Self::BrokenTool
				| Self::ChangedDuring
				| Self::FlakyTruth
				| Self::NoPlain
				| Self::RedBase
				| Self::Refused
				| Self::StaleTruth
				| Self::Unsteady
		)
	}

	pub(crate) const fn text(self) -> &'static str {
		match self {
			Self::BrokenTool => "plain command broken",
			Self::ChangedDuring => "edit during the run",
			Self::Contradiction => "contradiction",
			Self::Damage => "damage",
			Self::EndlessPass => "OK where the plain command never ends",
			Self::FalseFail => "false KO",
			Self::FalseTest => "test blamed wrongly",
			Self::FlakyTruth => "plain command flaky",
			Self::MissedTest => "test not named",
			Self::NoAnswer => "no answer",
			Self::NoPlain => "no plain command",
			Self::NoRoom => "no room",
			Self::NoVerdict => "no verdict",
			Self::RedBase => "red commit below",
			Self::Refused => "refused with a reason",
			Self::StaleTruth => "plain command stale",
			Self::Unsteady => "not steady",
			Self::WrongPass => "wrong pass",
		}
	}
}
