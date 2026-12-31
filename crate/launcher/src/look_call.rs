use crate::call::{Call, NONE};
use crate::deed::{Deed, OpenFlag};
use crate::place::{Follow, Place, at, here};

const AT_SYMLINK_FOLLOW: u64 = 0x400;
const AT_SYMLINK_NOFOLLOW: u64 = 0x100;
const IN_DONT_FOLLOW: u64 = 0x0200_0000;
const MASK_OF_INOTIFY: usize = 2;

pub(crate) static LOOK_LIST: [Call; 41] = [
	Call::new("access", [21, NONE, 33], look(here(0))),
	Call::new("chdir", [80, 49, 12], Deed::Enter(here(0))),
	Call::new("creat", [85, NONE, 8], open(here(0), OpenFlag::OfCreat)),
	Call::new("execve", [59, 221, 11], execute(here(0), Follow::Always)),
	Call::new("execveat", [322, 281, 358], execute(at(0, 1), unless(4))),
	Call::new("faccessat", [269, 48, 307], look(at(0, 1))),
	Call::new("faccessat2", [439; 3], look_with(at(0, 1), unless(3))),
	Call::new("file_getattr", [468; 3], look_with(at(0, 1), unless(4))),
	Call::new(
		"fstatat64",
		[NONE, NONE, 300],
		look_with(at(0, 1), unless(3)),
	),
	Call::new("fanotify_mark", [301, 263, NONE], look(at(3, 4))),
	Call::new("fanotify_mark (32 bit)", [NONE, NONE, 339], look(at(4, 5))),
	Call::new("fspick", [433; 3], look(at(0, 1))),
	Call::new("getdents", [78, NONE, 141], Deed::List),
	Call::new("getdents64", [217, 61, 220], Deed::List),
	Call::new("getxattr", [191, 8, 229], look(here(0))),
	Call::new("getxattrat", [464; 3], look_with(at(0, 1), unless(2))),
	Call::new("inotify_add_watch", [254, 27, 292], WATCH),
	Call::new("lgetxattr", [192, 9, 230], look_at_link(here(0))),
	Call::new("listxattr", [194, 11, 232], look(here(0))),
	Call::new("listxattrat", [465; 3], look_with(at(0, 1), unless(2))),
	Call::new("llistxattr", [195, 12, 233], look_at_link(here(0))),
	Call::new("lstat", [6, NONE, 107], look_at_link(here(0))),
	Call::new("lstat64", [NONE, NONE, 196], look_at_link(here(0))),
	Call::new(
		"name_to_handle_at",
		[303, 264, 341],
		look_with(at(0, 1), when(4)),
	),
	Call::new(
		"newfstatat",
		[262, 79, NONE],
		look_with(at(0, 1), unless(3)),
	),
	Call::new("oldlstat", [NONE, NONE, 84], look_at_link(here(0))),
	Call::new("oldstat", [NONE, NONE, 18], look(here(0))),
	Call::new("open", [2, NONE, 5], open(here(0), OpenFlag::Argument(1))),
	Call::new("open_by_handle_at", [304, 265, 342], Deed::ByHandle),
	Call::new("open_tree", [428; 3], Deed::CloneTree(at(0, 1))),
	Call::new("open_tree_attr", [467; 3], Deed::CloneTree(at(0, 1))),
	Call::new(
		"openat",
		[257, 56, 295],
		open(at(0, 1), OpenFlag::Argument(2)),
	),
	Call::new("openat2", [437; 3], open(at(0, 1), OpenFlag::Structure(2))),
	Call::new("readdir", [NONE, NONE, 89], Deed::List),
	Call::new("readlink", [89, NONE, 85], look_at_link(here(0))),
	Call::new("readlinkat", [267, 78, 305], look_at_link(at(0, 1))),
	Call::new("stat", [4, NONE, 106], look(here(0))),
	Call::new("stat64", [NONE, NONE, 195], look(here(0))),
	Call::new("statfs", [137, 43, 99], look(here(0))),
	Call::new("statfs64", [NONE, NONE, 268], look(here(0))),
	Call::new("statx", [332, 291, 383], look_with(at(0, 1), unless(2))),
];

const WATCH: Deed = look_with(
	here(1),
	Follow::Unless {
		argument: MASK_OF_INOTIFY,
		bit: IN_DONT_FOLLOW,
	},
);

const fn execute(place: Place, follow: Follow) -> Deed {
	Deed::Execute(place, follow)
}

pub(crate) const fn look(place: Place) -> Deed {
	look_with(place, Follow::Always)
}

pub(crate) const fn look_at_link(place: Place) -> Deed {
	look_with(place, Follow::Never)
}

pub(crate) const fn look_with(place: Place, follow: Follow) -> Deed {
	Deed::Look(place, follow)
}

const fn open(place: Place, flag: OpenFlag) -> Deed {
	Deed::Open(place, flag)
}

pub(crate) const fn unless(argument: usize) -> Follow {
	Follow::Unless {
		argument,
		bit: AT_SYMLINK_NOFOLLOW,
	}
}

const fn when(argument: usize) -> Follow {
	Follow::When {
		argument,
		bit: AT_SYMLINK_FOLLOW,
	}
}
