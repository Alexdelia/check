use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use once::{FlightHolder, Key};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct LeaderStart {
	pub limit: Option<Duration>,
	pub started: Timestamp,
}

impl LeaderStart {
	pub(crate) fn is_over(self, own: Option<Duration>, now: Timestamp) -> bool {
		let Some(limit) = own else {
			return false;
		};
		self.limit.is_none_or(|known| limit < known)
			&& Duration::try_from(now.duration_since(self.started)).is_ok_and(|age| age >= limit)
	}

	pub(crate) fn keep(self, run_dir: &Path, flight: &Key) -> io::Result<()> {
		fs::write(place(run_dir, flight), serde_json::to_vec(&self)?)
	}

	pub(crate) fn of(holder: &FlightHolder, flight: &Key) -> Option<Self> {
		let FlightHolder::Named(run) = holder else {
			return None;
		};
		serde_json::from_slice(&fs::read(place(&run.run_dir, flight)).ok()?).ok()
	}
}

fn place(run_dir: &Path, flight: &Key) -> PathBuf {
	run_dir.join(format!("{flight}.start"))
}
