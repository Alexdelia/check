use tree::Stamp;

use crate::Access;
use crate::witness::is_link;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct FirstUse {
	pub own: Option<Stamp>,
	pub seen: Option<Stamp>,
}

impl FirstUse {
	pub(crate) fn is_of(&self, access: Access) -> bool {
		access != Access::Absent || self.own.as_ref().is_some_and(is_link)
	}

	pub(crate) fn leads_nowhere(own: Option<Stamp>) -> Self {
		let link = own.filter(is_link);
		Self {
			own: link,
			seen: link,
		}
	}

	pub(crate) const fn of_file(stamp: Stamp) -> Self {
		Self {
			own: Some(stamp),
			seen: Some(stamp),
		}
	}
}
