#include <arpa/inet.h>
#include <unistd.h>

int main(void) {
	struct sockaddr_in place = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
	socklen_t length = sizeof place;
	int server = socket(AF_INET, SOCK_STREAM, 0);
	int client = socket(AF_INET, SOCK_STREAM, 0);
	char answer = 0;
	if (bind(server, (void *)&place, length) || listen(server, 1)) return 1;
	if (getsockname(server, (void *)&place, &length)) return 1;
	if (connect(client, (void *)&place, length)) return 1;
	int visitor = accept(server, NULL, NULL);
	return write(visitor, "y", 1) != 1 || read(client, &answer, 1) != 1 || answer != 'y';
}
