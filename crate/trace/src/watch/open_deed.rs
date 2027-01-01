use std::io;

use launcher::{OpenFlag, Place};
use rustix::fs::{FileType, OFlags};

use crate::action::Action;
use crate::byte_path::{SEPARATOR, is_absolute, joined, normal, parent_folder};
use crate::opening::moment_list;
use crate::path_use::Moment;
use crate::watch::caller::{Caller, alias, number};
use crate::watch::doubt::{Doubt, Sign};
use crate::watch::finding::Finding;
use crate::watch::landing::landing;
use crate::watch::look_deed::looked_at;
use crate::watch::sight::{Sight, inside};
use crate::watch::target::Target;
use crate::watch::thing::Thing;

const DOUBTFUL_CREATION: [Moment; 2] = [Moment::Create, Moment::Keep];
const DOUBTFUL_WRITE: [Moment; 2] = [Moment::Exist, Moment::Keep];
const FLAG_OF_CREAT: OFlags = OFlags::CREATE.union(OFlags::TRUNC).union(OFlags::WRONLY);
const IN_ROOT: u64 = 0x10;
const NOT_OPENED: OFlags = OFlags::PATH;

#[derive(Clone, Copy, Debug)]
struct Wish {
	flag: OFlags,
	is_in_root: bool,
}

impl Wish {
	const fn creates(self) -> bool {
		self.flag.contains(OFlags::CREATE)
			&& !self.flag.contains(OFlags::PATH)
			&& !self.flag.contains(OFlags::TMPFILE)
	}

	const fn follows(self) -> bool {
		!self.flag.contains(OFlags::NOFOLLOW)
			&& !self.flag.contains(OFlags::EXCL.union(OFlags::CREATE))
	}

	fn is_granted(self, thing: &Thing, thread: u32) -> bool {
		if self.flag.contains(NOT_OPENED) {
			return !self.flag.contains(OFlags::DIRECTORY) || thing.is_folder();
		}
		let is_temporary = self.flag.contains(OFlags::TMPFILE);
		let wants_folder = self.flag.contains(OFlags::DIRECTORY);
		let is_kind_right = thing.kind != FileType::Symlink
			&& (!wants_folder || thing.is_folder())
			&& (is_temporary || !self.writes() || !thing.is_folder());
		is_kind_right
			&& (self.flag.contains(OFlags::WRONLY) || thing.may_be_read(thread))
			&& (!self.writes() || thing.may_be_written(thread))
	}

	fn read(caller: &mut Caller<'_>, given: OpenFlag) -> io::Result<Self> {
		let (bit_set, resolve) = match given {
			OpenFlag::Argument(at) => (caller.argument(at), 0),
			OpenFlag::OfCreat => (u64::from(FLAG_OF_CREAT.bits()), 0),
			OpenFlag::Structure(at) => {
				let address = caller.argument(at);
				let text = caller.byte_list(address, 24)?;
				let word = |start: usize| {
					number(text.get(start..start.saturating_add(8)).unwrap_or_default())
				};
				(word(0), word(16))
			}
		};
		let low = bit_set & u64::from(u32::MAX);
		Ok(Self {
			flag: OFlags::from_bits_retain(u32::try_from(low).unwrap_or_default()),
			is_in_root: resolve & IN_ROOT != 0,
		})
	}

	const fn writes(self) -> bool {
		self.flag.contains(OFlags::WRONLY)
			|| self.flag.contains(OFlags::RDWR)
			|| self.flag.contains(OFlags::TRUNC)
	}
}

fn action_list(target: &Target, moment_list: &[Moment], follows: bool) -> Vec<Action> {
	let name = target.name();
	let real = target.other_name().filter(|real| *real != name);
	let alias = real.clone().map(|other| alias(name.clone(), other));
	[Some(name), real]
		.into_iter()
		.flatten()
		.flat_map(|path| {
			moment_list
				.iter()
				.map(move |moment| Action::note(path.clone(), *moment, follows))
		})
		.chain(alias)
		.collect()
}

fn created(caller: &mut Caller<'_>, target: &Target, wish: Wish) -> io::Result<()> {
	let Some(real) = landing(&target.path, wish.follows(), caller.thread)? else {
		caller.note(target.path.clone(), Moment::Absent, wish.follows());
		return Ok(());
	};
	caller.tell(Finding::Folder(parent_folder(&real)));
	tell_document(caller, &real, wish);
	let mut name_list = vec![target.name()];
	let mut done = Vec::new();
	if real != target.path {
		done.push(alias(target.path.clone(), real.clone()));
		name_list.push(real.clone());
	}
	done.extend(name_list.into_iter().flat_map(|name| {
		moment_list(wish.flag)
			.iter()
			.map(move |moment| Action::note(name.clone(), *moment, wish.follows()))
	}));
	caller.tell(Finding::Doubt(Doubt {
		done,
		otherwise: vec![
			Action::note(target.parent(), Moment::Stat, true),
			Action::note(target.path.clone(), Moment::Absent, wish.follows()),
		],
		sign: Sign::Made(real),
	}));
	Ok(())
}

fn found(caller: &mut Caller<'_>, target: &Target, thing: &Thing, wish: Wish) {
	let is_new_only = wish.creates() && wish.flag.contains(OFlags::EXCL);
	if is_new_only || !wish.is_granted(thing, caller.thread) {
		caller.note_target(target, Moment::Stat, wish.follows());
		return;
	}
	if let Some(real) = &thing.real {
		caller.tell(Finding::Folder(parent_folder(real)));
		tell_document(caller, real, wish);
	}
	let done = action_list(target, moment_list(wish.flag), wish.follows());
	if !wish.flag.contains(OFlags::TRUNC) || wish.flag.contains(NOT_OPENED) {
		for action in done {
			caller.tell(Finding::Done(action));
		}
		return;
	}
	let doubtful = if wish.creates() {
		DOUBTFUL_CREATION
	} else {
		DOUBTFUL_WRITE
	};
	caller.tell(Finding::Doubt(Doubt {
		done,
		otherwise: action_list(target, &doubtful, wish.follows()),
		sign: Sign::Changed {
			before: thing.stamp,
			path: thing.real.clone().unwrap_or_else(|| target.path.clone()),
		},
	}));
}

fn in_root(caller: &mut Caller<'_>, place: Place, wish: Wish) -> io::Result<Option<Target>> {
	let address = caller.argument(place.path);
	let Some(text) = caller.memory.text(caller.thread, address)? else {
		return Ok(None);
	};
	let Some(folder) = caller.folder(place)?.filter(|path| is_absolute(path)) else {
		return Ok(None);
	};
	let start = text
		.iter()
		.position(|byte| *byte != SEPARATOR)
		.unwrap_or(text.len());
	let path = normal(joined(&folder, text.get(start..).unwrap_or_default()));
	let sight = inside(&folder, &text, wish.follows())?;
	caller
		.seen_as(Some(&folder), path, sight, text.ends_with(b"/"))
		.map(Some)
}

pub(crate) fn opened(caller: &mut Caller<'_>, place: Place, given: OpenFlag) -> io::Result<()> {
	let wish = Wish::read(caller, given)?;
	let found_target = if wish.is_in_root {
		in_root(caller, place, wish)?
	} else {
		caller.target(place, wish.follows())?
	};
	let Some(mut target) = found_target else {
		return Ok(());
	};
	target.wants_folder |= wish.flag.contains(OFlags::DIRECTORY);
	match &target.sight {
		Sight::There(thing) if target.usable_thing().is_some() => {
			found(caller, &target, thing, wish);
		}
		Sight::Missing if wish.creates() => return created(caller, &target, wish),
		Sight::Refused if wish.creates() => {
			caller.note(target.parent(), Moment::Stat, true);
			looked_at(caller, &target, wish.follows());
		}
		Sight::Missing | Sight::NotFolder | Sight::Refused | Sight::There(_) | Sight::TooLong => {
			looked_at(caller, &target, wish.follows());
		}
	}
	Ok(())
}

fn tell_document(caller: &mut Caller<'_>, real: &[u8], wish: Wish) {
	if let Some(name) = caller
		.part_view
		.filter(|_| wish.writes() && !wish.flag.contains(NOT_OPENED))
		.and_then(|view| view.document_name(real))
	{
		caller.tell(Finding::Document(name));
	}
}
