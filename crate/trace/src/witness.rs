use rustix::fs::FileType;
use tree::Stamp;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Witness<'seen> {
	pub first: Option<&'seen Stamp>,
	pub known: Option<&'seen Stamp>,
	pub own: Option<&'seen Stamp>,
	pub told: Option<&'seen Stamp>,
}

impl Witness<'_> {
	pub(crate) fn has_seen(&self, now: &Stamp) -> bool {
		let told_file = self.told.filter(|stamp| !is_link(stamp));
		let is_other = |stamp: Option<&Stamp>| stamp.is_some_and(|seen| seen != now);
		[self.first, told_file, self.known].contains(&Some(now))
			&& !is_other(self.first)
			&& !is_other(told_file)
	}

	pub(crate) fn is_turned(&self, own: &Stamp) -> bool {
		let is_other = |stamp: &Stamp| stamp != own;
		self.told
			.filter(|stamp| is_link(stamp))
			.is_some_and(is_other)
			|| self
				.own
				.filter(|stamp| is_link(stamp) || is_link(own))
				.is_some_and(is_other)
	}
}

pub(crate) fn is_folder(stamp: &Stamp) -> bool {
	FileType::from_raw_mode(stamp.mode()).is_dir()
}

pub(crate) fn is_link(stamp: &Stamp) -> bool {
	FileType::from_raw_mode(stamp.mode()).is_symlink()
}
