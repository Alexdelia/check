#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

union control {
	char text[CMSG_SPACE(sizeof(int))];
	struct cmsghdr head;
};

static int has_sent(int socket, int descriptor) {
	char byte = 'a';
	union control control = {0};
	struct iovec content = {&byte, 1};
	struct msghdr message = {.msg_iov = &content, .msg_iovlen = 1, .msg_control = control.text, .msg_controllen = sizeof control.text};
	control.head.cmsg_len = CMSG_LEN(sizeof descriptor);
	control.head.cmsg_level = SOL_SOCKET;
	control.head.cmsg_type = SCM_RIGHTS;
	memcpy(CMSG_DATA(&control.head), &descriptor, sizeof descriptor);
	return sendmsg(socket, &message, 0) == 1;
}

static int has_read(int socket) {
	char byte;
	int descriptor;
	union control control;
	struct iovec content = {&byte, 1};
	struct msghdr message = {.msg_iov = &content, .msg_iovlen = 1, .msg_control = control.text, .msg_controllen = sizeof control.text};
	if (recvmsg(socket, &message, 0) != 1) {
		return 0;
	}
	memcpy(&descriptor, CMSG_DATA(&control.head), sizeof descriptor);
	return read(descriptor, &byte, 1) == 1;
}

int main(void) {
	int pair[2];
	int status;
	if (socketpair(AF_UNIX, SOCK_STREAM, 0, pair) != 0) {
		return 1;
	}
	if (fork() == 0) {
		char name[64];
		snprintf(name, sizeof name, "document/%d.json", getpid());
		close(open(name, O_CREAT | O_WRONLY, 0644));
		_exit(!has_read(pair[1]));
	}
	if (!has_sent(pair[0], open("a", O_RDONLY))) {
		return 1;
	}
	return wait(&status) < 0 || status != 0;
}
