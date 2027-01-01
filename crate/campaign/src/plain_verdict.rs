use serde::{Deserialize, Serialize};

use crate::machine_trouble::machine_trouble;
use crate::reader::Reading;
use crate::runner::Ended;

const KILLED: &str = "killed by a signal";
const NOT_STARTED_LIST: [i32; 2] = [126, 127];

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PlainVerdict {
	Broken(String),
	Failed,
	Late,
	Passed,
}

impl PlainVerdict {
	pub(crate) fn is_crowded(&self) -> bool {
		matches!(self, Self::Broken(reason) if machine_trouble(reason).is_some())
	}

	pub(crate) const fn is_judged(&self) -> bool {
		matches!(self, Self::Failed | Self::Passed)
	}

	pub(crate) fn of(ended: &Ended, text: &str, reading: &Reading, has_to_test: bool) -> Self {
		match ended.code {
			None => Self::Broken(KILLED.to_owned()),
			Some(_) if ended.is_late => Self::Late,
			Some(code) if NOT_STARTED_LIST.contains(&code) => {
				Self::Broken(format!("exit {code}: {error}", error = first_error(text)))
			}
			Some(0_i32) if !reading.failed.is_empty() => {
				Self::Broken("exit 0 and a failing test".to_owned())
			}
			Some(0_i32) if has_to_test && reading.test_count.unwrap_or(0) == 0 => {
				Self::Broken("exit 0 and no test".to_owned())
			}
			Some(0_i32) => Self::Passed,
			Some(_) => {
				machine_trouble(text).map_or(Self::Failed, |reason| Self::Broken(reason.to_owned()))
			}
		}
	}
}

fn first_error(text: &str) -> String {
	text.lines()
		.map(str::trim)
		.find(|line| !line.is_empty())
		.unwrap_or("no output")
		.to_owned()
}
