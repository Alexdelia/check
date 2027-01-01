use rustix::fs::FileType;

use crate::byte_path::parent_folder;
use crate::path_use::Moment;
use crate::watch::door::at_door;
use crate::watch::sight::Sight;
use crate::watch::thing::Thing;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Target {
	pub path: Vec<u8>,
	pub sight: Sight,
	pub wants_folder: bool,
}

impl Target {
	pub(crate) fn file(&self) -> Option<Vec<u8>> {
		let thing = self.thing()?;
		(thing.kind == FileType::RegularFile)
			.then(|| thing.real.clone().unwrap_or_else(|| self.path.clone()))
	}

	pub(crate) const fn moment_without(&self) -> Option<Moment> {
		match self.sight {
			Sight::Missing => Some(Moment::Absent),
			Sight::NotFolder if !self.wants_folder => Some(Moment::Absent),
			Sight::NotFolder | Sight::Refused | Sight::There(_) => Some(Moment::Stat),
			Sight::TooLong => None,
		}
	}

	pub(crate) fn name(&self) -> Vec<u8> {
		self.other_name()
			.filter(|_| at_door(&self.path).is_some())
			.unwrap_or_else(|| self.path.clone())
	}

	pub(crate) fn other_name(&self) -> Option<Vec<u8>> {
		self.thing()?.real.clone().filter(|real| *real != self.path)
	}

	pub(crate) fn parent(&self) -> Vec<u8> {
		parent_folder(&self.path)
	}

	pub(crate) const fn thing(&self) -> Option<&Thing> {
		self.sight.thing()
	}

	pub(crate) fn usable_thing(&self) -> Option<&Thing> {
		self.thing()
			.filter(|thing| !self.wants_folder || thing.is_folder())
	}
}
