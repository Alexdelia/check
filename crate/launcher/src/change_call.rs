use crate::call::{Call, NONE};
use crate::deed::Deed;
use crate::look_call::{look, look_at_link, look_with, unless};
use crate::place::{Follow, Place, at, here};

pub(crate) static CHANGE_LIST: [Call; 38] = [
	Call::new("chmod", [90, NONE, 15], mode(here(0), Follow::Always)),
	Call::new("chown", [92, NONE, 182], look(here(0))),
	Call::new("chown32", [NONE, NONE, 212], look(here(0))),
	Call::new("fchmod", [91, 52, 94], Deed::ChangeModeOfDescriptor),
	Call::new("fchmodat", [268, 53, 306], mode(at(0, 1), Follow::Always)),
	Call::new("fchmodat2", [452; 3], mode(at(0, 1), unless(3))),
	Call::new("fchownat", [260, 54, 298], look_with(at(0, 1), unless(4))),
	Call::new("file_setattr", [469; 3], look_with(at(0, 1), unless(4))),
	Call::new("futimesat", [261, NONE, 299], look(at(0, 1))),
	Call::new("lchown", [94, NONE, 16], look_at_link(here(0))),
	Call::new("lchown32", [NONE, NONE, 198], look_at_link(here(0))),
	Call::new("link", [86, NONE, 9], hard_link(here(0), here(1))),
	Call::new("linkat", [265, 37, 303], hard_link(at(0, 1), at(2, 3))),
	Call::new("lremovexattr", [198, 15, 236], look_at_link(here(0))),
	Call::new("lsetxattr", [189, 6, 227], look_at_link(here(0))),
	Call::new("mkdir", [83, NONE, 39], Deed::Make(here(0))),
	Call::new("mkdirat", [258, 34, 296], Deed::Make(at(0, 1))),
	Call::new("mknod", [133, NONE, 14], Deed::Make(here(0))),
	Call::new("mknodat", [259, 33, 297], Deed::Make(at(0, 1))),
	Call::new("mount_setattr", [442; 3], look(at(0, 1))),
	Call::new("removexattr", [197, 14, 235], look(here(0))),
	Call::new("removexattrat", [466; 3], look_with(at(0, 1), unless(2))),
	Call::new("rename", [82, NONE, 38], rename(here(0), here(1))),
	Call::new("renameat", [264, 38, 302], rename(at(0, 1), at(2, 3))),
	Call::new("renameat2", [316, 276, 353], rename(at(0, 1), at(2, 3))),
	Call::new("rmdir", [84, NONE, 40], Deed::Remove(here(0))),
	Call::new("setxattr", [188, 5, 226], look(here(0))),
	Call::new("setxattrat", [463; 3], look_with(at(0, 1), unless(2))),
	Call::new("symlink", [88, NONE, 83], symbolic_link(here(1))),
	Call::new("symlinkat", [266, 36, 304], symbolic_link(at(1, 2))),
	Call::new("truncate", [76, 45, 92], Deed::Empty(here(0))),
	Call::new("truncate64", [NONE, NONE, 193], Deed::Empty(here(0))),
	Call::new("unlink", [87, NONE, 10], Deed::Remove(here(0))),
	Call::new("unlinkat", [263, 35, 301], Deed::Remove(at(0, 1))),
	Call::new("utime", [132, NONE, 30], look(here(0))),
	Call::new("utimensat", [280, 88, 320], look_with(at(0, 1), unless(3))),
	Call::new(
		"utimensat_time64",
		[NONE, NONE, 412],
		look_with(at(0, 1), unless(3)),
	),
	Call::new("utimes", [235, NONE, 271], look(here(0))),
];

const fn hard_link(source: Place, target: Place) -> Deed {
	Deed::HardLink(source, target)
}

const fn mode(place: Place, follow: Follow) -> Deed {
	Deed::ChangeMode(place, follow)
}

const fn rename(source: Place, target: Place) -> Deed {
	Deed::Rename(source, target)
}

const fn symbolic_link(place: Place) -> Deed {
	Deed::SymbolicLink(place, 0)
}
