use listener::Condition;

use crate::extent::Extent;
use crate::handing_over::HANDING_OVER;
use crate::place::{Follow, Place};

const ADDRESS_OF_SENDTO: usize = 4;
pub const CLONE_FILES: u32 = 0x0400;
pub const CLONE_PARENT: u32 = 0x8000;
pub const CLONE_THREAD: u32 = 0x0001_0000;
const DESCRIPTOR_OF_WRITE: usize = 0;
const FLAG_OF_SENDMSG: usize = 2;
const OPERATION_OF_PRCTL: usize = 0;
pub const PR_SET_CHILD_SUBREAPER: u32 = 36;
const PR_SET_SECCOMP: u32 = 22;
const STANDARD_ERROR: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Deed {
	AsyncRing,
	Bind,
	ByHandle,
	ChangeMode(Place, Follow),
	ChangeModeOfDescriptor,
	CloneTree(Place),
	Connect,
	Empty(Place),
	Enter(Place),
	Execute(Place, Follow),
	Filter,
	HardLink(Place, Place),
	List,
	Look(Place, Follow),
	Make(Place),
	Mount,
	MoveTree,
	NewProcess(ProcessFlag),
	NewRoot,
	NewSession,
	Open(Place, OpenFlag),
	ProcessOption,
	Remove(Place),
	Rename(Place, Place),
	Send(Post),
	SocketCall,
	SymbolicLink(Place, usize),
	WriteError,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Post {
	ToAddress,
	WithHeader,
	WithHeaderList,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenFlag {
	Argument(usize),
	OfCreat,
	Structure(usize),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessFlag {
	Argument(usize),
	Structure(usize),
}

impl Deed {
	pub(crate) const fn condition(self, extent: Extent) -> Condition {
		match self {
			Self::ChangeMode(place, _)
			| Self::CloneTree(place)
			| Self::Empty(place)
			| Self::Enter(place)
			| Self::Execute(place, _)
			| Self::HardLink(_, place)
			| Self::Look(place, _)
			| Self::Make(place)
			| Self::Open(place, _)
			| Self::Remove(place)
			| Self::Rename(_, place)
			| Self::SymbolicLink(place, _) => Condition::UnlessNull {
				argument: place.path,
			},
			Self::Send(Post::ToAddress) => Condition::UnlessNull {
				argument: ADDRESS_OF_SENDTO,
			},
			Self::Send(Post::WithHeader) => Condition::Unless {
				argument: FLAG_OF_SENDMSG,
				value: HANDING_OVER.bits(),
			},
			Self::NewProcess(ProcessFlag::Argument(argument)) => Condition::WhenAnyBit {
				argument,
				unless: CLONE_THREAD,
				wanted: CLONE_FILES | CLONE_PARENT,
			},
			Self::ProcessOption => option_condition(extent),
			Self::WriteError => Condition::When {
				argument: DESCRIPTOR_OF_WRITE,
				value: STANDARD_ERROR,
			},
			Self::AsyncRing
			| Self::Bind
			| Self::ByHandle
			| Self::ChangeModeOfDescriptor
			| Self::Connect
			| Self::Filter
			| Self::List
			| Self::Mount
			| Self::MoveTree
			| Self::NewProcess(ProcessFlag::Structure(_))
			| Self::NewRoot
			| Self::NewSession
			| Self::Send(Post::WithHeaderList)
			| Self::SocketCall => Condition::Always,
		}
	}
}

const fn option_condition(extent: Extent) -> Condition {
	if matches!(extent, Extent::Divided) {
		Condition::WhenEither {
			argument: OPERATION_OF_PRCTL,
			value_list: [PR_SET_SECCOMP, PR_SET_CHILD_SUBREAPER],
		}
	} else {
		Condition::When {
			argument: OPERATION_OF_PRCTL,
			value: PR_SET_SECCOMP,
		}
	}
}
