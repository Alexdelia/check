use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::mem;

use launcher::{Architecture, Call, Deed, OpenFlag, Place};
use listener::{MARK, Notification};
use rustix::fs::OFlags;

use crate::byte_path::{has_parent_step, is_absolute, joined};
use crate::part_log::CountWay;
use crate::unseen::Unseen;
use crate::watch::caller::{Caller, WORKING_FOLDER, descriptor_of, place_link};
use crate::watch::cut::PartView;
use crate::watch::door::folder_behind;
use crate::watch::finding::Finding;
use crate::watch::interruption::SignalNews;
use crate::watch::known_look::{Look, LookWay};
use crate::watch::memory::Memory;
use crate::watch::program::Program;
use crate::watch::signal_deed::SignalCaller;
use crate::watch::understanding::understood;

const CHANGES: OFlags = OFlags::CREATE
	.union(OFlags::RDWR)
	.union(OFlags::TRUNC)
	.union(OFlags::WRONLY);
const READS_NO_FILE: OFlags = OFlags::DIRECTORY.union(OFlags::PATH).union(OFlags::WRONLY);
const OWN_LIST: [&[u8]; 3] = [b"/dev", b"/proc", b"//"];
const SIGNAL_AT_THE_END_OF_THE_PARENT: u64 = 1;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Question {
	architecture: Option<Architecture>,
	call: Option<&'static Call>,
	found: Notification,
}

impl Question {
	fn caller<'memory>(
		&self,
		memory: &'memory mut Memory,
		part_view: Option<&'memory PartView>,
		handed_in: &'memory BTreeSet<u64>,
		is_blind: bool,
	) -> Caller<'memory> {
		Caller {
			argument_list: self.found.argument_list,
			finding_list: Vec::new(),
			handed_in,
			is_blind,
			is_short: self.is_short(),
			memory,
			part_view,
			thread: self.found.thread,
		}
	}

	pub(crate) fn count_way(&self) -> CountWay {
		match self.deed() {
			Some(
				Deed::Execute(..) | Deed::HardLink(..) | Deed::Open(_, OpenFlag::Structure(_)),
			) => CountWay::Open,
			Some(Deed::List) => CountWay::List,
			Some(Deed::Open(_, OpenFlag::Argument(at))) => {
				let flag = self
					.found
					.argument_list
					.get(at)
					.copied()
					.unwrap_or_default();
				if flag & u64::from(READS_NO_FILE.bits()) == 0 {
					CountWay::Open
				} else {
					CountWay::Look
				}
			}
			_ => CountWay::Look,
		}
	}

	fn deed(&self) -> Option<Deed> {
		self.call.map(Call::deed)
	}

	pub(crate) fn error_text(&self, memory: &mut Memory, length: usize) -> Option<Vec<u8>> {
		if self.deed() != Some(Deed::WriteError) {
			return None;
		}
		let [_, address, given, ..] = self.found.argument_list;
		let is_long_enough = usize::try_from(given).is_ok_and(|size| size >= length);
		is_long_enough.then(|| memory.whole(self.found.thread, address, length).ok())?
	}

	pub(crate) fn finding_list(
		&self,
		memory: &mut Memory,
		part_view: Option<&PartView>,
		handed_in: &BTreeSet<u64>,
		is_blind: bool,
	) -> Vec<Finding> {
		let mut caller = self.caller(memory, part_view, handed_in, is_blind);
		let answer = self.call.map_or_else(
			|| Err(ErrorKind::Unsupported.into()),
			|known| understood(&mut caller, known),
		);
		let mut finding_list = mem::take(&mut caller.finding_list);
		if let Err(error) = answer {
			finding_list.push(not_followed(self.call.map(Call::name), &error));
		}
		finding_list
	}

	pub(crate) const fn found(&self) -> &Notification {
		&self.found
	}

	pub(crate) fn is_about_a_signal(&self) -> bool {
		let [operation, ..] = self.found.argument_list;
		match self.deed() {
			Some(Deed::ProcessControl) => {
				operation & u64::from(u32::MAX) == SIGNAL_AT_THE_END_OF_THE_PARENT
			}
			Some(Deed::Signal(_)) => true,
			_ => false,
		}
	}

	pub(crate) fn is_error_text(&self) -> bool {
		self.deed() == Some(Deed::WriteError)
	}

	pub(crate) fn is_execution(&self) -> bool {
		matches!(self.deed(), Some(Deed::Execute(..)))
	}

	pub(crate) fn is_only_a_look(&self) -> bool {
		match self.deed() {
			Some(Deed::Enter(_) | Deed::Execute(..) | Deed::List | Deed::Look(..)) => true,
			Some(Deed::Open(_, OpenFlag::Argument(at))) => {
				let flag = self.found.argument_list.get(at).copied();
				flag.is_some_and(|bit_set| bit_set & u64::from(CHANGES.bits()) == 0)
			}
			_ => false,
		}
	}

	pub(crate) fn is_refused(&self) -> bool {
		self.deed() == Some(Deed::AsyncRing)
	}

	fn is_short(&self) -> bool {
		self.architecture == Some(Architecture::I386)
	}

	pub(crate) fn is_the_end(&self) -> bool {
		let [first, ..] = self.found.argument_list;
		self.deed() == Some(Deed::Filter) && first == u64::from(MARK)
	}

	pub(crate) fn look(&self, memory: &mut Memory) -> Option<Look> {
		let argument_list = &self.found.argument_list;
		let (place, way) = way_of(self.deed()?, argument_list)?;
		let address = *argument_list.get(place.path)?;
		let path = memory.text(self.found.thread, address).ok()??;
		if path.is_empty() {
			return None;
		}
		let folder = if is_absolute(&path) {
			None
		} else {
			let told = place.folder.and_then(|at| argument_list.get(at));
			let number = told.map_or(WORKING_FOLDER, |argument| descriptor_of(*argument));
			let link = place_link(self.found.thread, number);
			Some(folder_behind(link.as_bytes()).ok()??)
		};
		let whole = joined(folder.as_deref().unwrap_or_default(), &path);
		let is_same_for_all =
			!OWN_LIST.iter().any(|own| whole.starts_with(own)) && !has_parent_step(&whole);
		is_same_for_all.then_some(Look { folder, path, way })
	}

	pub(crate) fn program(&self, memory: &mut Memory) -> io::Result<Program> {
		let Some(Deed::Execute(place, _)) = self.deed() else {
			return Err(ErrorKind::Unsupported.into());
		};
		Program::started_by(
			&mut self.caller(memory, None, &BTreeSet::new(), false),
			place,
		)
	}

	pub(crate) fn signal_news(&self, memory: &mut Memory) -> Option<SignalNews> {
		let mut caller = SignalCaller {
			argument_list: self.found.argument_list,
			is_short: self.is_short(),
			memory,
			thread: self.found.thread,
		};
		if let Deed::Signal(way) = self.deed()? {
			caller.news(way)
		} else {
			Some(caller.news_of_the_parent())
		}
	}
}

impl From<Notification> for Question {
	fn from(found: Notification) -> Self {
		let architecture = Architecture::of(found.architecture);
		Self {
			architecture,
			call: architecture.and_then(|known| known.call(found.number)),
			found,
		}
	}
}

fn not_followed(name: Option<&str>, error: &io::Error) -> Finding {
	let text = name.map_or_else(
		|| "a system call of another kind of processor".to_owned(),
		|call| format!("a path of `{call}` could not be read: {error}"),
	);
	Finding::Unseen(Unseen::NotFollowed(text))
}

fn way_of(deed: Deed, argument_list: &[u64; 6]) -> Option<(Place, LookWay)> {
	if let Deed::Look(place, follow) = deed {
		let way = if follow.is_wanted(argument_list) {
			LookWay::Follows
		} else {
			LookWay::OfLink
		};
		return Some((place, way));
	}
	if let Deed::Open(place, OpenFlag::Argument(at)) = deed {
		return Some((place, LookWay::Opens(*argument_list.get(at)?)));
	}
	None
}
