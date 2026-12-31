#define _GNU_SOURCE
#include <fcntl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define READ_NEW 8
#define READ_NOTHING 0
#define READ_OLD 7

struct race {
	const char *way;
	void (*change)(void);
	const char *opened;
	void (*undo)(void);
};

static pthread_barrier_t barrier;
static int delay;

static void put(const char *name, const char *text) {
	int file = open(name, O_CREAT | O_WRONLY | O_TRUNC, 0644);
	if (write(file, text, strlen(text)) < 0) exit(1);
	close(file);
}

static void folder_moved(void) { rename("stage", "real"); }
static void folder_moved_back(void) { rename("real", "stage"); }

static void link_replaced(void) { rename("next", "current"); }
static void link_replaced_back(void) {
	symlink("old", "next");
	rename("next", "current");
	symlink("new", "next");
}

static void link_doubled(void) { linkat(AT_FDCWD, "next", AT_FDCWD, "copy", 0); }
static void link_doubled_back(void) { unlink("copy"); }

static void file_replaced(void) { rename("draft", "state"); }
static void file_removed(void) { unlink("state"); }
static void file_emptied(void) { close(open("state", O_WRONLY | O_TRUNC)); }
static void nothing(void) {}

static const struct race race_list[] = {
	{"folder moved", folder_moved, "dangling/input", folder_moved_back},
	{"link replaced", link_replaced, "current/input", link_replaced_back},
	{"link doubled", link_doubled, "copy/input", link_doubled_back},
	{"file replaced", file_replaced, "state", nothing},
	{"file removed", file_removed, "state", nothing},
	{"file emptied", file_emptied, "state", nothing},
};

static void *changed(void *race) {
	pthread_barrier_wait(&barrier);
	for (volatile int at = 0; at < delay; at++) {
	}
	((const struct race *)race)->change();
	return NULL;
}

static int run(const struct race *race) {
	pthread_t thread;
	char first = 0;
	put("draft", "new\n");
	pthread_barrier_init(&barrier, NULL, 2);
	pthread_create(&thread, NULL, changed, (void *)race);
	pthread_barrier_wait(&barrier);
	int file = open(race->opened, O_RDONLY);
	ssize_t count = file < 0 ? 0 : read(file, &first, 1);
	pthread_join(thread, NULL);
	race->undo();
	if (count < 1) return READ_NOTHING;
	return first == 'n' ? READ_NEW : READ_OLD;
}

int main(int count, char **argument) {
	if (count < 3) return 1;
	delay = atoi(argument[2]);
	for (size_t at = 0; at < sizeof race_list / sizeof race_list[0]; at++) {
		if (!strcmp(argument[1], race_list[at].way)) return run(&race_list[at]);
	}
	return 1;
}
