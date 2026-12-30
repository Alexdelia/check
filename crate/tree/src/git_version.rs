use std::fmt::{self, Display, Formatter};
use std::path::Path;

use capture::{Call, Capture};

use crate::GitError;

const ANSWER_START: &str = "git version ";
pub const OLDEST_GIT: GitVersion = GitVersion {
	major: 2,
	minor: 30,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct GitVersion {
	major: u32,
	minor: u32,
}

impl GitVersion {
	#[must_use]
	pub fn installed(capture: &dyn Capture, directory: &Path) -> Option<Self> {
		let captured = capture
			.run(&Call::new("git", directory).argument("--version"))
			.ok()?;
		Self::parse(&captured.text())
	}

	fn parse(answer: &str) -> Option<Self> {
		let mut number_list = answer.strip_prefix(ANSWER_START)?.split('.');
		Some(Self {
			major: number_list.next()?.parse().ok()?,
			minor: number_list.next()?.parse().ok()?,
		})
	}

	#[must_use]
	pub fn refusal(capture: &dyn Capture, directory: &Path) -> Option<GitError> {
		Self::installed(capture, directory)
			.filter(|version| *version < OLDEST_GIT)
			.map(|version| GitError::TooOld { version })
	}
}

impl Display for GitVersion {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(f, "{major}.{minor}", major = self.major, minor = self.minor)
	}
}
