#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/filter.h>
#include <linux/openat2.h>
#include <linux/seccomp.h>
#include <pthread.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/mount.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define FOREIGN 0x40000000
#define MOST_LOOKS 2000000

static pthread_barrier_t barrier;
static int delay;

static int is_good(int file) {
	char first = 0;
	return file >= 0 && read(file, &first, 1) == 1 && first == 'g' ? 0 : 1;
}

static void ignored(int signal) { (void)signal; }

static int interrupted(int flag, int look_count) {
	struct sigaction action = {.sa_handler = ignored, .sa_flags = flag};
	struct itimerval timer = {{0, 100}, {0, 100}};
	struct stat found;
	sigaction(SIGALRM, &action, NULL);
	setitimer(ITIMER_REAL, &timer, NULL);
	for (int at = 0; at < look_count; at++) {
		if (stat("input", &found) < 0) {
			timer.it_value.tv_usec = timer.it_interval.tv_usec = 0;
			setitimer(ITIMER_REAL, &timer, NULL);
			return errno == EINTR ? 7 : 1;
		}
	}
	return 0;
}

static int strict(int by_prctl) {
	long answer = by_prctl ? prctl(PR_SET_SECCOMP, SECCOMP_MODE_STRICT)
						   : syscall(SYS_seccomp, SECCOMP_SET_MODE_STRICT, 0, NULL);
	if (answer) return 1;
	syscall(SYS_exit, 0);
	return 1;
}

static int not_dumpable(void) {
	int status = 1;
	prctl(PR_SET_DUMPABLE, 0);
	if (fork() == 0) _exit(is_good(open("input", O_RDONLY)));
	wait(&status);
	return WEXITSTATUS(status);
}

static int by_foreign_number(void) {
#ifdef __x86_64__
	syscall(SYS_open | FOREIGN, "input", O_RDONLY);
#endif
	return 0;
}

static int mounted_without_rights(void) {
	return mount("none", "folder", "tmpfs", 0, NULL) == 0 || is_good(open("input", O_RDONLY));
}

static int occupied(char **word) {
	struct sock_filter code[] = {
		BPF_STMT(BPF_LD | BPF_W | BPF_ABS, 0),
		BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, SYS_acct, 0, 1),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_USER_NOTIF),
		BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
	};
	struct sock_fprog filter = {.len = 4, .filter = code};
	if (geteuid() != 0) prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
	long listener = syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, SECCOMP_FILTER_FLAG_NEW_LISTENER, &filter);
	if (listener < 0) return 1;
	if (!word[0]) return 0;
	fcntl((int)listener, F_SETFD, 0);
	execvp(word[0], word);
	return 1;
}

static int on_own_file_system(void) {
	char option[128];
	int file = open("/dev/fuse", O_RDWR | O_CLOEXEC);
	if (file < 0) return 9;
	if (rmdir("full") == 0) return 1;
	snprintf(option, sizeof option, "fd=%d,rootmode=40000,user_id=0,group_id=0", file);
	if (fork() == 0) {
		if (mount("own", "full", "fuse", MS_NOSUID | MS_NODEV, option)) _exit(9);
		access("input", R_OK);
		_exit(umount2("full", MNT_DETACH));
	}
	int status = 1;
	wait(&status);
	return WEXITSTATUS(status);
}

static void *linked(void *unused) {
	(void)unused;
	pthread_barrier_wait(&barrier);
	for (volatile int at = 0; at < delay; at++) {
	}
	symlink("real", "link");
	return NULL;
}

static int linked_by_another_thread(const char *word) {
	pthread_t thread;
	delay = atoi(word);
	pthread_barrier_init(&barrier, NULL, 2);
	pthread_create(&thread, NULL, linked, NULL);
	pthread_barrier_wait(&barrier);
	int bad = is_good(open("link/input", O_RDONLY));
	pthread_join(thread, NULL);
	unlink("link");
	return bad ? 7 : 0;
}

static int in_root(const char *name) {
	struct open_how how = {.flags = O_RDONLY, .resolve = RESOLVE_IN_ROOT};
	int folder = open(".", O_PATH | O_DIRECTORY);
	return is_good((int)syscall(SYS_openat2, folder, name, &how, sizeof how));
}

static int by_secret_text(int is_structure) {
	struct open_how how = {.flags = O_CREAT | O_WRONLY | O_TRUNC, .mode = 0644};
	int memory = (int)syscall(SYS_memfd_secret, 0);
	if (memory < 0 || ftruncate(memory, 4096)) return 9;
	char *page = mmap(NULL, 4096, PROT_READ | PROT_WRITE, MAP_SHARED, memory, 0);
	if (page == MAP_FAILED) return 9;
	if (is_structure) {
		return syscall(SYS_openat2, AT_FDCWD, "made", memcpy(page, &how, sizeof how), sizeof how) < 0;
	}
	return is_good(open(strcpy(page, "input"), O_RDONLY));
}

static int spawned_with_an_open(char **environment) {
	struct stat found;
	struct timespec start, end;
	char *word[] = {"true", NULL};
	pid_t child;
	int status = 1;
	posix_spawn_file_actions_t action;
	if (stat("made", &found) == 0) return 1;
	posix_spawn_file_actions_init(&action);
	posix_spawn_file_actions_addopen(&action, 1, "made", O_CREAT | O_WRONLY | O_TRUNC, 0644);
	clock_gettime(CLOCK_MONOTONIC, &start);
	if (posix_spawnp(&child, "true", &action, NULL, word, environment)) return 1;
	clock_gettime(CLOCK_MONOTONIC, &end);
	waitpid(child, &status, 0);
	return status || (end.tv_sec - start.tv_sec) * 1000 + (end.tv_nsec - start.tv_nsec) / 1000000 > 500;
}

static int missed_what_its_vfork_child_moves(void) {
	struct stat found;
	int status = 1;
	close(open("draft", O_CREAT | O_WRONLY, 0644));
	if (stat("moved", &found) == 0) return 1;
	pid_t child = vfork();
	if (child == 0) {
		rename("draft", "moved");
		_exit(0);
	}
	waitpid(child, &status, 0);
	return status;
}

static int ended_under_signals(int child_count) {
	int bad = 0;
	for (int at = 0; at < child_count; at++) {
		pid_t child = fork();
		if (child == 0) {
			struct sigaction action = {.sa_handler = ignored};
			struct itimerval timer = {{0, 200}, {0, 200}};
			sigaction(SIGALRM, &action, NULL);
			setitimer(ITIMER_REAL, &timer, NULL);
			for (volatile int round = 0; round < 20000 + at * 70; round++) {
			}
			_exit(0);
		}
		int status = 1;
		waitpid(child, &status, 0);
		bad += status != 0;
	}
	return bad > 0;
}

int main(int count, char **argument, char **environment) {
	const char *way = count > 1 ? argument[1] : "nothing";
	if (!strcmp(way, "interrupted")) return interrupted(0, MOST_LOOKS);
	if (!strcmp(way, "interrupted, goes on")) return interrupted(SA_RESTART, 2000);
	if (!strcmp(way, "in root")) return in_root(argument[2]);
	if (!strcmp(way, "secret path")) return by_secret_text(0);
	if (!strcmp(way, "secret flags")) return by_secret_text(1);
	if (!strcmp(way, "spawned with an open")) return spawned_with_an_open(environment);
	if (!strcmp(way, "moved by a vfork child")) return missed_what_its_vfork_child_moves();
	if (!strcmp(way, "ended under signals")) return ended_under_signals(150);
	if (!strcmp(way, "strict by prctl")) return strict(1);
	if (!strcmp(way, "strict by seccomp")) return strict(0);
	if (!strcmp(way, "not dumpable")) return not_dumpable();
	if (!strcmp(way, "foreign number")) return by_foreign_number();
	if (!strcmp(way, "mounted without rights")) return mounted_without_rights();
	if (!strcmp(way, "occupied")) return occupied(argument + 2);
	if (!strcmp(way, "own file system")) return on_own_file_system();
	if (!strcmp(way, "linked by another thread")) return linked_by_another_thread(argument[2]);
	return 9;
}
