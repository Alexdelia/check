#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mount.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define MARK "begin of it"
#define SELF "./rare-cut"

extern char **environ;

static int shared;
static atomic_int waiting_thread;

static void require(int is_good, const char *what) {
	if (!is_good) {
		perror(what);
		_exit(1);
	}
}

static void write_document(void) {
	char name[64];
	snprintf(name, sizeof name, "document/%d.json", getpid());
	int file = open(name, O_CREAT | O_WRONLY, 0644);
	require(file >= 0, name);
	close(file);
}

static void look(const char *name) {
	char byte;
	int file = open(name, O_RDONLY);
	require(file >= 0 && read(file, &byte, 1) == 1, name);
	close(file);
}

static void begin(void) {
	require(write(2, MARK, strlen(MARK)) == (ssize_t)strlen(MARK), "mark");
}

static void start_self(char *way) {
	char *argument_list[] = {SELF, way, NULL};
	execve(SELF, argument_list, environ);
	require(0, "execve");
}

static void await_all(void) {
	while (wait(NULL) > 0) {
	}
}

static void *opens_what_waits(void *nothing) {
	waiting_thread = gettid();
	close(open("waiting", O_RDONLY));
	return nothing;
}

static int is_waiting(void) {
	char name[64];
	char place[64] = "";
	snprintf(name, sizeof name, "/proc/self/task/%d/wchan", waiting_thread);
	int file = open(name, O_RDONLY);
	ssize_t length = read(file, place, sizeof place - 1);
	close(file);
	return length > 1 && !strstr(place, "seccomp");
}

static void look_twice_around_a_mark(void) {
	pthread_t other;
	require(mkfifo("waiting", 0600) == 0 && link("waiting", "other") == 0, "mkfifo");
	int writer = open("other", O_RDWR);
	close(open("waiting", O_RDONLY));
	close(writer);
	require(pthread_create(&other, NULL, opens_what_waits, NULL) == 0, "pthread_create");
	while (!waiting_thread || !is_waiting()) {
		usleep(1000);
	}
	begin();
	close(open("other", O_WRONLY));
	pthread_join(other, NULL);
}

static void mount_before_a_mark(void) {
	require(unshare(CLONE_NEWUSER | CLONE_NEWNS) == 0, "unshare");
	require(mount("none", "/", NULL, MS_REC | MS_PRIVATE, NULL) == 0, "private");
	require(mount("none", "document", "tmpfs", 0, NULL) == 0, "mount");
	begin();
	look("b");
}

static int open_for_both(void *nothing) {
	(void)nothing;
	shared = open("a", O_RDONLY);
	write_document();
	return 0;
}

static void share_descriptors(void) {
	static char stack[1 << 16];
	char byte;
	pid_t child = clone(open_for_both, stack + sizeof stack, CLONE_FILES | CLONE_VM | SIGCHLD, NULL);
	require(child > 0, "clone");
	await_all();
	require(read(shared, &byte, 1) == 1, "shared");
	look("b");
}

static void leave_an_orphan(int starts_again) {
	int door[2];
	char byte;
	require(pipe2(door, O_CLOEXEC) == 0, "pipe2");
	if (fork() == 0) {
		pid_t own = getpid();
		close(door[1]);
		if (fork() == 0) {
			while (getppid() == own) {
				usleep(100);
			}
			look("a");
			_exit(0);
		}
		_exit(read(door[0], &byte, 1) != 0);
	}
	if (starts_again) {
		start_self("#rest");
	}
	write_document();
	close(door[1]);
}

static void rest(void) {
	await_all();
	look("b");
}

static void start_what_is_no_program(void) {
	char *argument_list[] = {"./bad", "#bad", NULL};
	look("b");
	execve("./bad", argument_list, environ);
	execve("./bad", argument_list, environ);
	look("a");
}

static void fail_to_start(const char *way) {
	char *argument_list[] = {"./bad", "#bad", NULL};
	int is_forked = !strcmp(way, "bad in a child");
	look("b");
	pid_t child = is_forked ? fork() : !strcmp(way, "bad in a vfork") ? vfork() : 0;
	if (child == 0) {
		execve("./bad", argument_list, environ);
		_exit(0);
	}
	await_all();
	look("a");
}

static void *start_and_end(void *nothing) {
	char *argument_list[] = {"./bad", "#bad", NULL};
	execve("./bad", argument_list, environ);
	return nothing;
}

static void fail_to_start_in_a_thread(void) {
	pthread_t other;
	require(pthread_create(&other, NULL, start_and_end, NULL) == 0, "pthread_create");
	pthread_join(other, NULL);
	look("a");
}

static void *remove_file(void *name) {
	require(unlink(name) == 0, name);
	return NULL;
}

static void change_in_short_lives(int count, int is_thread) {
	for (int at = 0; at < count; at++) {
		char name[32];
		pthread_t other;
		snprintf(name, sizeof name, "short/%d", at);
		if (is_thread) {
			require(pthread_create(&other, NULL, remove_file, name) == 0, "pthread_create");
			pthread_join(other, NULL);
		} else if (fork() == 0) {
			remove_file(name);
			_exit(0);
		} else {
			await_all();
		}
	}
	write_document();
	look("b");
}

int main(int count, char **argument_list) {
	const char *way = argument_list[1];
	int number = count > 2 ? atoi(argument_list[2]) : 0;
	alarm(60);
	if (!strcmp(way, "twice")) {
		look_twice_around_a_mark();
	} else if (!strcmp(way, "mount")) {
		mount_before_a_mark();
	} else if (!strcmp(way, "shared")) {
		share_descriptors();
	} else if (!strcmp(way, "adopted")) {
		require(prctl(PR_SET_CHILD_SUBREAPER, 1) == 0, "prctl");
		leave_an_orphan(0);
		rest();
	} else if (!strcmp(way, "adopted by the first")) {
		leave_an_orphan(1);
	} else if (!strcmp(way, "#rest")) {
		rest();
	} else if (!strcmp(way, "bad")) {
		start_what_is_no_program();
	} else if (!strcmp(way, "bad in a thread")) {
		fail_to_start_in_a_thread();
	} else if (!strncmp(way, "bad ", 4)) {
		fail_to_start(way);
	} else {
		change_in_short_lives(number, !strcmp(way, "thread"));
	}
	return 0;
}
