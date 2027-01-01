#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/filter.h>
#include <linux/openat2.h>
#include <linux/sched.h>
#include <linux/seccomp.h>
#include <pthread.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static char *program;

static int is_good(int file) {
	char first = 0;
	return file >= 0 && read(file, &first, 1) == 1 && first == 'g' ? 0 : 1;
}

static void *entered(void *folder) { return (void *)(long)chdir(folder); }

static int with_folder_of_another_thread(void) {
	pthread_t thread;
	pthread_create(&thread, NULL, entered, "folder");
	pthread_join(thread, NULL);
	return is_good(open("input", O_RDONLY));
}

static void *replaced(void *unused) {
	(void)unused;
	execl(program, program, "plain", (char *)NULL);
	return NULL;
}

static int replaced_by_another_thread(void) {
	pthread_t thread;
	pthread_create(&thread, NULL, replaced, NULL);
	pthread_join(thread, NULL);
	return 9;
}

static int with_clone3(void) {
	struct clone_args option = {.exit_signal = SIGCHLD};
	int status = 1;
	pid_t child = (pid_t)syscall(SYS_clone3, &option, sizeof option);
	if (child == 0) {
		_exit(is_good(open("folder/input", O_RDONLY)));
	}
	waitpid(child, &status, 0);
	return WEXITSTATUS(status);
}

static int orphan(void) {
	if (fork() == 0) {
		if (fork() == 0) {
			setsid();
			usleep(50000);
			_exit(is_good(open("folder/input", O_RDONLY)));
		}
		_exit(0);
	}
	wait(NULL);
	return 0;
}

static int with_openat2(__u64 resolve, const char *name) {
	struct open_how how = {.flags = O_RDONLY, .resolve = resolve};
	int folder = open("folder", O_PATH | O_DIRECTORY);
	return is_good((int)syscall(SYS_openat2, folder, name, &how, sizeof how));
}

static int by_descriptor(void) {
	char door[64];
	int file = open("folder/input", O_PATH);
	snprintf(door, sizeof door, "/proc/self/fd/%d", file);
	return is_good(open(door, O_RDONLY));
}

static int executed_by_descriptor(void) {
	char *argument[] = {program, "nothing", NULL};
	char *environment[] = {NULL};
	int file = open("folder/tool", O_PATH | O_CLOEXEC);
	syscall(SYS_execveat, file, "", argument, environment, AT_EMPTY_PATH);
	return 9;
}

static int in_a_deleted_folder(void) {
	mkdir("gone", 0755);
	int folder = open(".", O_PATH);
	int bad = chdir("gone") || rmdir("../gone") || open("input", O_RDONLY) >= 0;
	return bad | is_good(openat(folder, "folder/input", O_RDONLY));
}

static int at_the_end_of_a_page(void) {
	static const char name[] = "folder/input";
	long size = sysconf(_SC_PAGESIZE);
	char *page = mmap(NULL, (size_t)size * 2, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	munmap(page + size, (size_t)size);
	char *cut = page + size - 3;
	memcpy(cut, "abc", 3);
	int is_refused = open(cut, O_RDONLY) < 0 && errno == EFAULT;
	return !is_refused | is_good(open(memcpy(page + size - sizeof name, name, sizeof name), O_RDONLY));
}

static int far_below(int depth, int rest) {
	char name[1024] = "";
	static char deep[201];
	memset(deep, 'd', 200);
	for (int at = 0; at < depth; at++) {
		if (mkdir(deep, 0755) || chdir(deep)) {
			return 1;
		}
	}
	for (int at = 0; at < rest; at++) {
		strcat(strcat(name, deep), "/");
	}
	int file = open(strcat(name, "file"), O_RDWR | O_CREAT, 0644);
	return (write(file, "g", 1) != 1) != (rest > 0);
}

static int looked_at_by(long call) {
	static const char name[] = "folder/input";
	if (call == SYS_fanotify_mark) {
		syscall(call, -1, 0, 0L, AT_FDCWD, name);
	} else {
		syscall(call, AT_FDCWD, name, 0, NULL, 0);
	}
	return 0;
}

static int with_own_filter(int action, unsigned flag) {
	struct sock_filter code[] = {
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_getppid, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, (unsigned)action),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
	};
	struct sock_fprog filter = {.len = 4, .filter = code};
	prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	(void)syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, flag, &filter);
	return is_good(open("folder/input", O_RDONLY));
}

int main(int count, char **argument) {
	const char *way = count > 1 ? argument[1] : "nothing";
	program = argument[0];
	if (!strcmp(way, "nothing")) return 0;
	if (!strcmp(way, "plain")) return is_good(open("folder/input", O_RDONLY));
	if (!strcmp(way, "folder of another thread")) return with_folder_of_another_thread();
	if (!strcmp(way, "replaced by another thread")) return replaced_by_another_thread();
	if (!strcmp(way, "clone3")) return with_clone3();
	if (!strcmp(way, "orphan")) return orphan();
	if (!strcmp(way, "beneath")) return with_openat2(RESOLVE_BENEATH, "input");
	if (!strcmp(way, "in root")) return with_openat2(RESOLVE_IN_ROOT, "/../input");
	if (!strcmp(way, "descriptor")) return by_descriptor();
	if (!strcmp(way, "executed descriptor")) return executed_by_descriptor();
	if (!strcmp(way, "deleted folder")) return in_a_deleted_folder();
	if (!strcmp(way, "end of a page")) return at_the_end_of_a_page();
	if (!strcmp(way, "far below")) return far_below(30, 0);
	if (!strcmp(way, "far ahead")) return far_below(19, 2);
	if (!strcmp(way, "fspick")) return looked_at_by(SYS_fspick);
	if (!strcmp(way, "mount_setattr")) return looked_at_by(SYS_mount_setattr);
	if (!strcmp(way, "fanotify_mark")) return looked_at_by(SYS_fanotify_mark);
	if (!strcmp(way, "own filter")) return with_own_filter(SECCOMP_RET_ERRNO, 0);
	if (!strcmp(way, "own tracer")) return with_own_filter(SECCOMP_RET_TRACE, 0);
	if (!strcmp(way, "own listener")) return with_own_filter(SECCOMP_RET_USER_NOTIF, SECCOMP_FILTER_FLAG_NEW_LISTENER);
	return 9;
}
