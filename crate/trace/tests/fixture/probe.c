#define _GNU_SOURCE
#include <fcntl.h>
#include <linux/io_uring.h>
#include <pthread.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>

static const char *name;

static int is_good(int file) {
	char first = 0;
	return file >= 0 && read(file, &first, 1) == 1 && first == 'g' ? 0 : 1;
}

static void *read_in_thread(void *unused) {
	(void)unused;
	return (void *)(long)is_good(open(name, O_RDONLY));
}

static int in_thread(void) {
	pthread_t thread;
	void *answer = (void *)1;
	pthread_create(&thread, NULL, read_in_thread, NULL);
	pthread_join(thread, &answer);
	return (int)(long)answer;
}

static int in_child(char *program) {
	int status = 1;
	pid_t child = vfork();
	if (child == 0) {
		execl(program, program, "open", name, (char *)NULL);
		_exit(9);
	}
	waitpid(child, &status, 0);
	return WEXITSTATUS(status);
}

static int mapped(void) {
	int file = open(name, O_RDONLY);
	char *text = mmap(NULL, 1, PROT_READ, MAP_PRIVATE, file, 0);
	return text != MAP_FAILED && *text == 'g' ? 0 : 1;
}

static int through_ring(void) {
	struct io_uring_params parameter;
	memset(&parameter, 0, sizeof parameter);
	if (syscall(SYS_io_uring_setup, 4, &parameter) >= 0) {
		return 0;
	}
	return is_good(open(name, O_RDONLY));
}

static int many(int count) {
	int bad = 0;
	char path[64] = "many/00000";
	for (int number = 0; number < count; number++) {
		for (int digit = 0, rest = number; digit < 5; digit++, rest /= 10) {
			path[9 - digit] = (char)('0' + rest % 10);
		}
		int file = open(path, O_RDONLY);
		bad |= is_good(file);
		close(file);
	}
	return bad;
}

int main(int count, char **argument) {
	struct statx state;
	const char *way = argument[1];
	name = argument[count - 1];
	if (strcmp(way, "open") == 0) {
		return is_good(open(name, O_RDONLY));
	}
	if (strcmp(way, "folder") == 0) {
		return is_good(openat(open("folder", O_PATH | O_DIRECTORY), name, O_RDONLY));
	}
	if (strcmp(way, "thread") == 0) {
		return in_thread();
	}
	if (strcmp(way, "vfork") == 0) {
		return in_child(argument[0]);
	}
	if (strcmp(way, "map") == 0) {
		return mapped();
	}
	if (strcmp(way, "ring") == 0) {
		return through_ring();
	}
	if (strcmp(way, "statx") == 0) {
		return statx(AT_FDCWD, name, 0, STATX_SIZE, &state) == 0 && state.stx_size == 5 ? 0 : 1;
	}
	if (strcmp(way, "access") == 0) {
		return access(name, X_OK) == 0 ? 0 : 1;
	}
	if (strcmp(way, "many") == 0) {
		return many(atoi(argument[2]));
	}
	return 9;
}
