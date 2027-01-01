#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

int main(void) {
	char entry[64];
	char name[64];
	int folder = open(".", O_RDONLY | O_DIRECTORY);
	if (syscall(SYS_getdents64, folder, entry, sizeof entry) <= 0) {
		return 1;
	}
	snprintf(name, sizeof name, "document/%d.json", getpid());
	close(open(name, O_CREAT | O_WRONLY, 0644));
	for (int count = 0; count < 2; count++) {
		if (syscall(SYS_getdents64, folder, entry, sizeof entry) <= 0) {
			return 1;
		}
	}
	return 0;
}
