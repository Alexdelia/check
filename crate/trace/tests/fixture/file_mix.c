#define _GNU_SOURCE
#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static void opened(const char *name, int flag) {
	int file = open(name, flag | O_NONBLOCK, 0644);
	if (file < 0) {
		return;
	}
	if ((flag & O_ACCMODE) != O_RDONLY && !(flag & O_PATH)) {
		(void)!write(file, "x", 1);
	}
	close(file);
}

static void listed(const char *name) {
	DIR *folder = opendir(name);
	while (folder && readdir(folder)) {
	}
	if (folder) {
		closedir(folder);
	}
}

static void done(int turn, int deed, const char *one, const char *two) {
	static const int flag_list[] = {
		O_RDONLY, O_WRONLY, O_RDWR, O_WRONLY | O_CREAT, O_WRONLY | O_CREAT | O_TRUNC,
		O_RDWR | O_CREAT, O_WRONLY | O_CREAT | O_EXCL, O_WRONLY | O_TRUNC, O_WRONLY | O_APPEND | O_CREAT,
		O_RDONLY | O_DIRECTORY, O_PATH, O_RDONLY | O_NOFOLLOW, O_RDONLY | O_CREAT,
	};
	static const int flag_count = sizeof flag_list / sizeof *flag_list;
	struct stat state;
	struct statx more;
	char text[64];
	if (deed < flag_count) {
		opened(one, flag_list[deed]);
		return;
	}
	switch (deed - flag_count) {
	case 0: (void)!stat(one, &state); break;
	case 1: (void)!lstat(one, &state); break;
	case 2: (void)!access(one, W_OK); break;
	case 3: (void)!readlink(one, text, sizeof text); break;
	case 4: (void)!statx(AT_FDCWD, one, 0, STATX_SIZE, &more); break;
	case 5: (void)!mkdir(one, 0755); break;
	case 6: (void)!rmdir(one); break;
	case 7: (void)!unlink(one); break;
	case 8: (void)!rename(one, two); break;
	case 9: (void)!renameat2(AT_FDCWD, one, AT_FDCWD, two, RENAME_NOREPLACE); break;
	case 10: (void)!renameat2(AT_FDCWD, one, AT_FDCWD, two, RENAME_EXCHANGE); break;
	case 11: (void)!link(one, two); break;
	case 12: (void)!symlink(one, two); break;
	case 13: (void)!truncate(one, 100 + turn); break;
	case 14: (void)!chmod(one, 0700 + turn); break;
	case 15: listed(one); break;
	case 16: (void)!chdir(one); break;
	case 17: (void)!mkfifo(one, 0644); break;
	default: abort();
	}
}

int main(int count, char **argument) {
	for (int at = 1; at + 2 < count; at += 3) {
		done(at / 3, atoi(argument[at]), argument[at + 1], argument[at + 2]);
	}
	return 0;
}
