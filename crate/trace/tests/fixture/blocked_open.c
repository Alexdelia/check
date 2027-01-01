#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static atomic_int thread;

static void *waits_for_a_writer(void *nothing) {
	thread = gettid();
	close(open("waiting", O_RDONLY));
	return nothing;
}

static int is_waiting(void) {
	char name[64];
	char place[64] = "";
	snprintf(name, sizeof name, "/proc/self/task/%d/wchan", thread);
	int file = open(name, O_RDONLY);
	ssize_t length = read(file, place, sizeof place - 1);
	close(file);
	return length > 1 && !strstr(place, "seccomp");
}

int main(void) {
	char name[64];
	pthread_t other;
	alarm(20);
	if (mkfifo("waiting", 0600) != 0 || pthread_create(&other, NULL, waits_for_a_writer, NULL) != 0) {
		return 1;
	}
	while (!thread || !is_waiting()) {
		usleep(1000);
	}
	snprintf(name, sizeof name, "document/%d.json", getpid());
	close(open(name, O_CREAT | O_WRONLY, 0644));
	close(open("waiting", O_WRONLY));
	return pthread_join(other, NULL);
}
