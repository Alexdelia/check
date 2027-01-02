#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static int require(int is_good, const char *what) {
	if (!is_good) {
		perror(what);
		_exit(1);
	}
	return 1;
}

int main(int count, char **way_list) {
	require(count == 2 && symlink("other", "link") == 0, "link");
	const char *way = way_list[1];
	if (!strcmp(way, "symlink")) {
		require(symlink("nowhere", "link/new") == 0, "link/new");
	} else if (!strcmp(way, "rename")) {
		require(rename("link/there", "link/new") == 0, "rename");
	} else if (!strcmp(way, "mkdir")) {
		require(mkdirat(AT_FDCWD, "link/new", 0755) == 0, "mkdir");
	} else if (!strcmp(way, "hard")) {
		require(link("link/there", "link/new") == 0, "hard");
	}
	require(remove("link/new") == 0 && unlink("link") == 0, "remove");
	return 0;
}
