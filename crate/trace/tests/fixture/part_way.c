#define _GNU_SOURCE
#include <dirent.h>
#include <fcntl.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#define SELF "ignored/way"

extern char **environ;

static void require(int is_good, const char *what) {
	if (!is_good) {
		perror(what);
		_exit(1);
	}
}

static void await_end_of(pthread_t thread) {
	void *number;
	char name[64];
	pthread_join(thread, &number);
	snprintf(name, sizeof name, "/proc/self/task/%ld", (long)number);
	while (access(name, F_OK) == 0) {
		usleep(100);
	}
}

static void await(pid_t child) {
	int state = 0;
	require(waitpid(child, &state, 0) == child, "waitpid");
	require(WIFSIGNALED(state) || WEXITSTATUS(state) == 0, "child");
}

static void read_file(char name) {
	char path[] = "folder/x";
	char text[8];
	path[7] = name;
	int file = open(path, O_RDONLY);
	require(file >= 0 && read(file, text, sizeof text) > 0, path);
	close(file);
}

static void list_folder(void) {
	DIR *folder = opendir("folder");
	require(folder != NULL, "opendir");
	while (readdir(folder) != NULL) {
	}
	closedir(folder);
}

static void write_document(pid_t process) {
	char path[64];
	snprintf(path, sizeof path, "ignored/document/%d.json", process);
	int file = open(path, O_WRONLY | O_CREAT | O_APPEND, 0644);
	require(file >= 0 && write(file, "{}\n", 3) == 3, path);
	close(file);
}

static void write_document_below(pid_t process) {
	char name[32];
	int folder = open("ignored/way-to-document", O_PATH | O_DIRECTORY);
	snprintf(name, sizeof name, "./%d.json", process);
	int file = openat(folder, name, O_RDWR | O_CREAT, 0644);
	require(file >= 0, name);
	close(file);
	close(folder);
}

static void start_self(char *content) {
	char *argument_list[] = {SELF, content, NULL};
	execve(SELF, argument_list, environ);
	require(0, "execve");
}

static void *start_self_in_thread(void *content) {
	start_self(content);
	return NULL;
}

static void run(const char *program);

static void leave(void) {
	while (wait(NULL) > 0) {
	}
	_exit(0);
}

static void *run_in_thread(void *content) {
	run(content);
	return (void *)(long)gettid();
}

static int run_in_clone(void *content) {
	run(content);
	leave();
	return 0;
}

static void run_orphan(const char *content, int is_killed) {
	int door[2];
	char nothing;
	require(pipe(door) == 0, "pipe");
	pid_t middle = fork();
	if (middle == 0) {
		pid_t own = getpid();
		if (fork() == 0) {
			while (getppid() == own) {
				usleep(100);
			}
			run(content);
			leave();
		}
		if (is_killed) {
			kill(own, SIGKILL);
		}
		_exit(0);
	}
	close(door[1]);
	await(middle);
	require(read(door[0], &nothing, 1) == 0, "orphan");
	close(door[0]);
}

static void run_group(char way, char *content) {
	static char stack[1 << 16];
	pid_t child;
	pthread_t thread;
	switch (way) {
	case 'C':
		child = clone(run_in_clone, stack + sizeof stack, CLONE_FILES | CLONE_FS | SIGCHLD, content);
		await(child);
		break;
	case 'D':
		run_orphan(content, 0);
		break;
	case 'F':
	case 'O':
		child = fork();
		if (child == 0) {
			run(content);
			leave();
		}
		if (way == 'F') {
			await(child);
		}
		break;
	case 'K':
		run_orphan(content, 1);
		break;
	case 'P': {
		char *argument_list[] = {SELF, content, NULL};
		require(posix_spawn(&child, SELF, NULL, NULL, argument_list, environ) == 0, "posix_spawn");
		await(child);
		break;
	}
	case 'T':
		require(pthread_create(&thread, NULL, run_in_thread, content) == 0, "pthread_create");
		await_end_of(thread);
		break;
	case 'V':
		child = vfork();
		if (child == 0) {
			start_self(content);
		}
		await(child);
		break;
	case 'X':
		start_self(content);
		break;
	case 'Y':
		require(pthread_create(&thread, NULL, start_self_in_thread, content) == 0, "pthread_create");
		pause();
		break;
	default:
		require(0, "way");
	}
}

static size_t length_of_group(const char *start) {
	size_t depth = 0;
	for (size_t at = 0;; at++) {
		require(start[at] != 0, "group");
		depth += start[at] == '(';
		depth -= start[at] == ')';
		if (depth == 0) {
			return at + 1;
		}
	}
}

static void run(const char *program) {
	for (const char *at = program; *at != 0; at++) {
		if (*at >= 'a' && *at <= 'z') {
			read_file(*at);
		} else if (*at == 'L') {
			list_folder();
		} else if (*at == 'S') {
			setsid();
		} else if (*at == '!') {
			write_document(getpid());
		} else if (*at == '~') {
			write_document_below(getpid());
		} else if (*at == '^') {
			write_document(getppid());
		} else if (*at != '#') {
			size_t length = length_of_group(at + 1);
			char *content = strndup(at + 2, length - 2);
			run_group(*at, content);
			free(content);
			at += length;
		}
	}
}

int main(int count, char **argument_list) {
	require(count == 2, "argument");
	run(argument_list[1]);
	leave();
}
