use crate::watch::door::{at_door, through_own_door};

#[test]
fn door_and_what_is_behind_it_are_told_apart() {
	for (path, expected) in [
		("/proc/12/cwd/a/b", Some(("/proc/12/cwd", "/a/b"))),
		("/proc/12/exe", Some(("/proc/12/exe", ""))),
		("/proc/12/fd/3", Some(("/proc/12/fd/3", ""))),
		("/proc/12/fd/3/a", Some(("/proc/12/fd/3", "/a"))),
		(
			"/proc/12/task/13/root/a",
			Some(("/proc/12/task/13/root", "/a")),
		),
		("/proc/12/fd", None),
		("/proc/12/status", None),
		("/proc/net/cwd", None),
		("/proc", None),
		("/", None),
		("/home/proc/12/cwd", None),
	] {
		let expected_byte = expected.map(|(door, rest)| (door.as_bytes(), rest.as_bytes()));
		assert_eq!(at_door(path.as_bytes()), expected_byte, "{path}");
	}
}

#[test]
fn own_door_is_the_door_of_the_caller() {
	for (path, expected) in [
		("/proc/self/fd/3", "/proc/7/fd/3"),
		("/proc//self/./cwd/a", "/proc/7/cwd/a"),
		("/proc/thread-self", "/proc/7"),
		("/dev/fd/4", "/proc/7/fd/4"),
		("/dev/stdin", "/proc/7/fd/0"),
		("/dev/stdin2", "/dev/stdin2"),
		("/proc/selfish", "/proc/selfish"),
	] {
		let found = through_own_door(path.as_bytes().to_vec(), 7);
		assert_eq!(found, expected.as_bytes(), "{path}");
	}
}
