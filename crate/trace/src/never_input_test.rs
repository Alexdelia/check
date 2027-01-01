use crate::never_input::is_never_input;

#[test]
fn device_is_no_input_but_a_file_in_shared_memory_is() {
	for (path, expected) in [
		("/dev", true),
		("/dev/null", true),
		("/dev/shm", false),
		("/dev/shm/project/a.txt", false),
		("/dev/shmem", true),
		("/dev/shm/../null", false),
		("/devoted", false),
		("/proc/self/maps", true),
	] {
		assert_eq!(is_never_input(path.as_bytes()), expected, "{path}");
	}
}
