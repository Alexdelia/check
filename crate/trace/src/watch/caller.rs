use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStringExt as _;

use launcher::Place;

use crate::action::{Action, ActionKind};
use crate::byte_path::{is_absolute, joined, lexical, parent, path_buf};
use crate::first_use::FirstUse;
use crate::path_use::Moment;
use crate::unseen::Unseen;
use crate::watch::cut::PartView;
use crate::watch::door::{at_door, folder_behind, outside_a_door, through_own_door};
use crate::watch::finding::Finding;
use crate::watch::memory::Memory;
use crate::watch::right::has_own_rights;
use crate::watch::sight::{Sight, sight};
use crate::watch::target::Target;
use crate::watch::thing::{Thing, followed_stamp_at, stamp_at};
use crate::witness::is_link;

const FOLDER_END_LIST: [&[u8]; 3] = [b"/", b"/.", b"/.."];
const HERE: Place = Place {
	folder: None,
	path: 0,
};
const LONGEST_PATH: usize = 4096;
const PARENT_STEP: &[u8] = b"/..";
pub(crate) const WORKING_FOLDER: i32 = -100;

#[derive(Debug)]
pub(crate) struct Caller<'memory> {
	pub argument_list: [u64; 6],
	pub finding_list: Vec<Finding>,
	pub handed_in: &'memory BTreeSet<u64>,
	pub is_blind: bool,
	pub is_short: bool,
	pub memory: &'memory mut Memory,
	pub part_view: Option<&'memory PartView>,
	pub thread: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Name {
	Empty,
	Nothing,
	Path {
		folder: Option<Vec<u8>>,
		path: Vec<u8>,
		wants_folder: bool,
	},
}

impl Caller<'_> {
	pub(crate) fn argument(&self, at: usize) -> u64 {
		self.argument_list.get(at).copied().unwrap_or_default()
	}

	pub(crate) fn byte_list(&mut self, address: u64, length: usize) -> io::Result<Vec<u8>> {
		self.memory.whole(self.thread, address, length)
	}

	pub(crate) fn descriptor(&self, at: usize) -> i32 {
		descriptor_of(self.argument(at))
	}

	pub(crate) fn descriptor_target(&mut self, at: usize) -> io::Result<Option<Target>> {
		let path = place_link(self.thread, self.descriptor(at)).into_bytes();
		let sight = sight(&path, true, self.thread)?;
		if sight == Sight::Refused {
			return Err(ErrorKind::PermissionDenied.into());
		}
		self.seen_as(None, path, sight, false).map(Some)
	}

	pub(crate) fn folder(&mut self, place: Place) -> io::Result<Option<Vec<u8>>> {
		let descriptor = place
			.folder
			.map_or(WORKING_FOLDER, |at| self.descriptor(at));
		let link = place_link(self.thread, descriptor);
		let target = match folder_behind(link.as_bytes()) {
			Ok(Some(target)) => target,
			Ok(None) => return Ok(Some(link.into_bytes())),
			Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
			Err(error) => return Err(error),
		};
		self.tell(Finding::Folder(target.clone()));
		Ok(Some(target))
	}

	fn know_folder_before_parent_step(&mut self, path: &[u8]) -> io::Result<()> {
		for (at, _) in path
			.windows(PARENT_STEP.len())
			.enumerate()
			.filter(|(_, window)| *window == PARENT_STEP)
		{
			let before = path.get(..at).unwrap_or_default();
			let real = sight(before, true, self.thread)?.real_folder();
			if let Some(folder) =
				real.filter(|known| *known == lexical(before).into_os_string().into_vec())
			{
				self.tell(Finding::Folder(folder));
			}
		}
		Ok(())
	}

	fn may_reach_more(&self, folder: Option<&[u8]>) -> io::Result<bool> {
		if !has_own_rights(self.thread) {
			return Ok(true);
		}
		folder.map_or(Ok(false), |known| {
			Ok(sight(known, true, self.thread)? == Sight::Refused)
		})
	}

	pub(crate) fn name(&mut self, place: Place) -> io::Result<Name> {
		let address = self.argument(place.path);
		self.memory
			.text(self.thread, address)?
			.map_or(Ok(Name::Nothing), |text| self.named(place, &text))
	}

	pub(crate) fn named(&mut self, place: Place, text: &[u8]) -> io::Result<Name> {
		if text.is_empty() {
			return Ok(Name::Empty);
		}
		let folder = if is_absolute(text) {
			None
		} else {
			match self.folder(place)? {
				Some(folder) if is_absolute(&folder) => Some(folder),
				_ => return Ok(Name::Nothing),
			}
		};
		let whole = joined(folder.as_deref().unwrap_or_default(), text);
		if whole.len() >= LONGEST_PATH {
			return Err(ErrorKind::InvalidFilename.into());
		}
		Ok(Name::Path {
			folder,
			path: outside_a_door(through_own_door(whole, self.thread))?,
			wants_folder: FOLDER_END_LIST.iter().any(|end| text.ends_with(end)),
		})
	}

	pub(crate) fn note(&mut self, path: Vec<u8>, moment: Moment, follows: bool) {
		self.tell(Finding::Done(Action::note(path, moment, follows)));
	}

	pub(crate) fn note_target(&mut self, target: &Target, moment: Moment, follows: bool) {
		let other = target.other_name().filter(|_| follows);
		self.note(target.name(), moment, follows);
		if let Some(real) = other {
			self.tell(Finding::Folder(parent(&real).to_vec()));
			self.note(real, moment, follows);
		}
	}

	pub(crate) fn seen_as(
		&mut self,
		folder: Option<&[u8]>,
		path: Vec<u8>,
		sight: Sight,
		wants_folder: bool,
	) -> io::Result<Target> {
		if sight == Sight::Refused && self.may_reach_more(folder)? {
			self.tell(Finding::Unseen(Unseen::NotFollowed(format!(
				"{path}: only the command could reach it",
				path = path_buf(path.clone()).display()
			))));
		}
		if let Some(first) = first_use(&path, &sight) {
			self.tell(Finding::Named(path.clone(), first));
		}
		if let Some((real, stamp)) = sight.thing().and_then(Thing::seen) {
			self.tell(Finding::Seen(real, stamp));
		}
		let target = Target {
			path,
			sight,
			wants_folder,
		};
		if self.part_view.is_some() {
			self.tell(Finding::Counted(target.name()));
			if let Some(real) = target.other_name().filter(|real| *real != target.name()) {
				self.tell(Finding::Counted(real));
			}
		}
		Ok(target)
	}

	pub(crate) fn target(&mut self, place: Place, follows: bool) -> io::Result<Option<Target>> {
		let name = self.name(place)?;
		self.target_at(name, follows)
	}

	fn target_at(&mut self, name: Name, follows: bool) -> io::Result<Option<Target>> {
		let Name::Path {
			folder,
			path,
			wants_folder,
		} = name
		else {
			return Ok(None);
		};
		self.know_folder_before_parent_step(&path)?;
		let sight = sight(&path, follows || wants_folder, self.thread)?;
		self.seen_as(folder.as_deref(), path, sight, wants_folder)
			.map(Some)
	}

	pub(crate) fn target_named(&mut self, text: &[u8]) -> io::Result<Option<Target>> {
		let name = self.named(HERE, text)?;
		self.target_at(name, true)
	}

	pub(crate) fn target_or_descriptor(
		&mut self,
		place: Place,
		follows: bool,
	) -> io::Result<Option<Target>> {
		match (self.name(place)?, place.folder) {
			(Name::Empty, Some(at)) => self.descriptor_target(at),
			(name, _) => self.target_at(name, follows),
		}
	}

	pub(crate) fn tell(&mut self, finding: Finding) {
		self.finding_list.push(finding);
	}

	pub(crate) fn word(&mut self, address: u64) -> io::Result<u64> {
		let length = if self.is_short {
			size_of::<u32>()
		} else {
			size_of::<u64>()
		};
		self.byte_list(address, length).map(|found| number(&found))
	}
}

pub(crate) fn alias(path: Vec<u8>, real: Vec<u8>) -> Action {
	Action::new(ActionKind::OpenAs, path).with_target(real)
}

pub(crate) const fn descriptor_of(argument: u64) -> i32 {
	let [first, second, third, fourth, ..] = argument.to_le_bytes();
	i32::from_le_bytes([first, second, third, fourth])
}

fn first_use(path: &[u8], sight: &Sight) -> Option<FirstUse> {
	if at_door(path).is_some() {
		return None;
	}
	let Some(thing) = sight.thing() else {
		return Some(FirstUse::leads_nowhere(stamp_at(path)));
	};
	if thing.real.as_deref() != Some(path) {
		return Some(FirstUse {
			own: stamp_at(path),
			seen: Some(thing.stamp),
		});
	}
	is_link(&thing.stamp).then(|| FirstUse {
		own: Some(thing.stamp),
		seen: followed_stamp_at(path).or(Some(thing.stamp)),
	})
}

pub(crate) fn number(byte_list: &[u8]) -> u64 {
	byte_list
		.iter()
		.rev()
		.fold(0, |value, byte| (value << 8_u32) | u64::from(*byte))
}

pub(crate) fn place_link(thread: u32, descriptor: i32) -> String {
	if descriptor == WORKING_FOLDER {
		format!("/proc/{thread}/cwd")
	} else {
		format!("/proc/{thread}/fd/{descriptor}")
	}
}
