use std::ffi::OsString;
use std::path::Path;

const LONGEST_PATH: &str = "4096";

const NO_ASYNC_RING: &str = "inject=io_uring_setup:error=ENOSYS";

const QUIT_ON_SIGNAL: &str = "2";

const SIGNAL_THAT_MAY_KILL: &str = "--signal=!SIGCHLD,SIGCONT,SIGURG,SIGWINCH";

const SYSCALL_LIST: [&str; 81] = [
	"?access",
	"?bind",
	"?chdir",
	"?chmod",
	"?chown",
	"?chown32",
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
	"?fchmod",
	"?fchmodat",
	"?fchmodat2",
	"?fchownat",
	"?fork",
	"?fstatat64",
	"?futimesat",
	"?getdents",
	"?getdents64",
	"?getxattr",
	"?io_uring_setup",
	"?lchown",
	"?lchown32",
	"?lgetxattr",
	"?link",
	"?linkat",
	"?listxattr",
	"?llistxattr",
	"?lremovexattr",
	"?lsetxattr",
	"?lstat",
	"?lstat64",
	"?mkdir",
	"?mkdirat",
	"?mknod",
	"?mknodat",
	"?mount",
	"?move_mount",
	"?name_to_handle_at",
	"?newfstatat",
	"?open",
	"?open_tree",
	"?openat",
	"?openat2",
	"?pivot_root",
	"?readlink",
	"?readlinkat",
	"?removexattr",
	"?rename",
	"?renameat",
	"?renameat2",
	"?rmdir",
	"?rseq",
	"?sendmmsg",
	"?sendmsg",
	"?sendto",
	"?setns",
	"?setxattr",
	"?stat",
	"?stat64",
	"?statfs",
	"?statfs64",
	"?statx",
	"?symlink",
	"?symlinkat",
	"?truncate",
	"?truncate64",
	"?umount2",
	"?unlink",
	"?unlinkat",
	"?utime",
	"?utimensat",
	"?utimensat_time64",
	"?utimes",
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
		"-q",
		"-y",
		"-s",
		LONGEST_PATH,
		SIGNAL_THAT_MAY_KILL,
		"--decode-pids=pidns",
		"-e",
		"status=!detached",
		"-e",
		&trace,
		"-e",
		NO_ASYNC_RING,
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
