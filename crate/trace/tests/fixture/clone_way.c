#define _GNU_SOURCE
#include <fcntl.h>
#include <linux/sched.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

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

static void await_all(void) {
	while (wait(NULL) > 0) {
	}
}

static long divided(unsigned long flag, int is_new_call) {
	struct clone_args wish = {.flags = flag, .exit_signal = flag & CLONE_PARENT ? 0 : SIGCHLD};
	return is_new_call ? syscall(SYS_clone3, &wish, sizeof wish)
			   : syscall(SYS_clone, flag | SIGCHLD, 0, 0, 0, 0);
}

static void start_a_sibling(int is_new_call) {
	int begin[2], end[2];
	char byte;
	require(pipe2(begin, O_CLOEXEC) == 0 && pipe2(end, O_CLOEXEC) == 0, "pipe2");
	if (fork() == 0) {
		close(begin[1]);
		require(read(begin[0], &byte, 1) == 1, "begin");
		long sibling = divided(CLONE_PARENT, is_new_call);
		require(sibling >= 0, "clone");
		if (sibling == 0) {
			look("a");
			_exit(write(end[1], "x", 1) != 1);
		}
		require(read(end[0], &byte, 1) == 1, "end");
		look("b");
		write_document();
		_exit(0);
	}
	write_document();
	require(write(begin[1], "x", 1) == 1, "begin");
	await_all();
}

static void leave_a_descriptor(int is_new_call) {
	char byte;
	long child = divided(CLONE_FILES, is_new_call);
	require(child >= 0, "clone");
	if (child == 0) {
		int file = open("a", O_RDONLY);
		write_document();
		_exit(file < 0 || dup2(file, 100) != 100);
	}
	await_all();
	write_document();
	require(read(100, &byte, 1) == 1, "shared");
	look("b");
}

int main(int count, char **way_list) {
	alarm(60);
	require(count == 3, "usage");
	int is_new_call = !strcmp(way_list[2], "clone3");
	if (!strcmp(way_list[1], "sibling")) {
		start_a_sibling(is_new_call);
	} else {
		leave_a_descriptor(is_new_call);
	}
	return 0;
}
