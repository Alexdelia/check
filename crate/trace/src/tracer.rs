use std::ffi::OsString;
use std::path::Path;

const LONGEST_PATH: &str = "4096";

const QUIT_ON_SIGNAL: &str = "2";

const SYSCALL_LIST: [&str; 45] = [
	"?access",
	"?bind",
	"?chdir",
	"?chroot",
	"?clone",
	"?clone3",
	"?connect",
	"?creat",
	"?execve",
	"?execveat",
	"?faccessat",
	"?faccessat2",
	"?fchdir",
	"?fork",
	"?getdents",
	"?getdents64",
	"?io_uring_setup",
	"?link",
	"?linkat",
	"?lstat",
	"?mkdir",
	"?mkdirat",
	"?mknod",
	"?mknodat",
	"?mount",
	"?move_mount",
	"?newfstatat",
	"?open",
	"?openat",
	"?openat2",
	"?pivot_root",
	"?rename",
	"?renameat",
	"?renameat2",
	"?rmdir",
	"?rseq",
	"?stat",
	"?statx",
	"?symlink",
	"?symlinkat",
	"?truncate",
	"?truncate64",
	"?unlink",
	"?unlinkat",
	"?vfork",
];

#[must_use]
pub fn tracer_argument_list(output: &Path) -> Vec<OsString> {
	let trace = format!("trace={list}", list = SYSCALL_LIST.join(","));
	[
		"-f",
		"--seccomp-bpf",
		"-I",
		QUIT_ON_SIGNAL,
		"-qq",
		"-y",
		"-s",
		LONGEST_PATH,
		"--signal=none",
		"-e",
		"status=!detached",
		"-e",
		&trace,
		"-o",
	]
	.into_iter()
	.map(OsString::from)
	.chain([
		Path::new(".").join(output).into_os_string(),
		OsString::from("--"),
	])
	.collect()
}
