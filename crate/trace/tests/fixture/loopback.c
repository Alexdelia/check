#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

#define NOT_SUPPORTED 9

typedef struct {
	struct sockaddr_storage text;
	socklen_t length;
	int family, kind;
} Place;

static Place at_port(int family, int kind, const char *host, int port) {
	Place place = {.family = family, .kind = kind};
	if (family == AF_INET) {
		struct sockaddr_in *own = (void *)&place.text;
		own->sin_family = AF_INET;
		own->sin_port = htons(port);
		inet_pton(AF_INET, host, &own->sin_addr);
		place.length = sizeof *own;
	} else {
		struct sockaddr_in6 *own = (void *)&place.text;
		own->sin6_family = AF_INET6;
		own->sin6_port = htons(port);
		inet_pton(AF_INET6, host, &own->sin6_addr);
		place.length = sizeof *own;
	}
	return place;
}

static Place at_name(int kind, const char *name) {
	Place place = {.family = AF_UNIX, .kind = kind};
	struct sockaddr_un *own = (void *)&place.text;
	own->sun_family = AF_UNIX;
	strcpy(own->sun_path, name);
	place.length = offsetof(struct sockaddr_un, sun_path) + strlen(name) + 1;
	if (name[0] == '@') {
		own->sun_path[0] = 0;
		place.length--;
	}
	return place;
}

static int bound(const Place *place, int shares) {
	int door = socket(place->family, place->kind, 0);
	if (shares) setsockopt(door, SOL_SOCKET, SO_REUSEPORT, &shares, sizeof shares);
	if (bind(door, (const void *)&place->text, place->length)) return -1;
	return place->kind != SOCK_DGRAM && listen(door, 16) ? -1 : door;
}

static Place place_of(int door, Place place, const char *host) {
	struct sockaddr_storage found;
	socklen_t length = sizeof found;
	getsockname(door, (void *)&found, &length);
	int port = ntohs(((struct sockaddr_in *)&found)->sin_port);
	return at_port(place.family, place.kind, host, port);
}

static int asked(const Place *place) {
	char answer = 0;
	int visitor = socket(place->family, place->kind, 0);
	if (connect(visitor, (const void *)&place->text, place->length)) return 1;
	if (write(visitor, "?", 1) != 1 || read(visitor, &answer, 1) != 1) return 2;
	close(visitor);
	return answer != '!';
}

static void *serve(void *known) {
	int door = *(int *)known, kind;
	socklen_t length = sizeof kind;
	getsockopt(door, SOL_SOCKET, SO_TYPE, &kind, &length);
	for (char text;;) {
		struct sockaddr_storage from;
		socklen_t from_length = sizeof from;
		if (kind == SOCK_DGRAM) {
			if (recvfrom(door, &text, 1, 0, (void *)&from, &from_length) != 1) return NULL;
			sendto(door, "!", 1, 0, (void *)&from, from_length);
		} else {
			int guest = accept(door, NULL, NULL);
			if (guest < 0) return NULL;
			if (read(guest, &text, 1) == 1 && write(guest, "!", 1) != 1) return NULL;
			close(guest);
		}
	}
}

static int with_server(int door, const Place *place, int by_process) {
	pthread_t thread;
	pid_t child = 0;
	if (by_process) {
		prctl(PR_SET_PDEATHSIG, SIGKILL);
		child = fork();
		if (child == 0) {
			prctl(PR_SET_PDEATHSIG, SIGKILL);
			serve(&door);
			_exit(0);
		}
		close(door);
	} else {
		pthread_create(&thread, NULL, serve, &door);
		pthread_detach(thread);
	}
	int answer = asked(place);
	if (child) {
		kill(child, SIGKILL);
		waitpid(child, NULL, 0);
	}
	return answer;
}

static int own_port(int family, int kind, const char *bound_to, const char *asked_at, int by_process) {
	Place anywhere = at_port(family, kind, bound_to, 0);
	int door = bound(&anywhere, 0);
	if (door < 0) return NOT_SUPPORTED;
	Place place = place_of(door, anywhere, asked_at);
	return with_server(door, &place, by_process);
}

static int from_four_to_six(void) {
	Place anywhere = at_port(AF_INET6, SOCK_STREAM, "::", 0);
	int door = bound(&anywhere, 0);
	if (door < 0) return NOT_SUPPORTED;
	Place as_six = place_of(door, anywhere, "::ffff:127.0.0.1");
	int port = ntohs(((struct sockaddr_in6 *)&as_six.text)->sin6_port);
	Place as_four = at_port(AF_INET, SOCK_STREAM, "127.0.0.1", port);
	return with_server(door, &as_six, 0) || asked(&as_four);
}

static int own_name(int kind, const char *name, const char *asked_at, const char *moved_to) {
	Place place = at_name(kind, name);
	int door = bound(&place, 0);
	if (door < 0) return 3;
	if (moved_to && rename(name, moved_to)) return 4;
	if (!strcmp(asked_at, "link") && symlink(name, asked_at)) return 5;
	Place wanted = at_name(kind, asked_at);
	return with_server(door, &wanted, 0);
}

static int beside(int port) {
	Place place = at_port(AF_INET, SOCK_STREAM, "127.0.0.1", port);
	int door = bound(&place, 1);
	if (door < 0) return 3;
	pthread_t thread;
	pthread_create(&thread, NULL, serve, &door);
	pthread_detach(thread);
	int visitor = socket(AF_INET, SOCK_STREAM, 0);
	return connect(visitor, (void *)&place.text, place.length) != 0;
}

static int handed_in(int door) {
	Place place = place_of(door, at_port(AF_INET, SOCK_STREAM, "127.0.0.1", 0), "127.0.0.1");
	return with_server(door, &place, 0);
}

static int bound_after_it_was_handed_in(int door) {
	Place place = at_port(AF_INET, SOCK_STREAM, "127.0.0.1", 0);
	if (bind(door, (void *)&place.text, place.length) || listen(door, 4)) return 3;
	return handed_in(door);
}

static int out_of_its_network(int port) {
	Place place = at_port(AF_INET, SOCK_STREAM, "127.0.0.1", port);
	int door = socket(AF_INET, SOCK_STREAM, 0);
	if (unshare(CLONE_NEWUSER | CLONE_NEWNET)) return NOT_SUPPORTED;
	connect(door, (void *)&place.text, place.length);
	return 0;
}

static int serving(const char *name) {
	Place place = at_name(SOCK_STREAM, name);
	int door = bound(&place, 0);
	if (door < 0) return 3;
	prctl(PR_SET_PDEATHSIG, SIGKILL);
	close(open("ready", O_CREAT | O_WRONLY, 0644));
	serve(&door);
	return 0;
}

static int knocked(const char *name) {
	Place place = at_name(SOCK_STREAM, name);
	int visitor = socket(AF_UNIX, SOCK_STREAM, 0);
	return connect(visitor, (void *)&place.text, place.length) != 0;
}

static int waited(void) {
	Place anywhere = at_port(AF_INET, SOCK_STREAM, "127.0.0.1", 0);
	int door = bound(&anywhere, 0);
	Place place = place_of(door, anywhere, "127.0.0.1");
	close(door);
	if (asked(&place) == 0) return 3;
	door = bound(&place, 0);
	return door < 0 ? 4 : with_server(door, &place, 0);
}

static int many(int count) {
	Place anywhere = at_port(AF_INET, SOCK_STREAM, "127.0.0.1", 0);
	int door = bound(&anywhere, 0);
	Place place = place_of(door, anywhere, "127.0.0.1");
	pthread_t thread;
	pthread_create(&thread, NULL, serve, &door);
	pthread_detach(thread);
	int bad = 0;
	for (int at = 0; at < count; at++) bad += asked(&place) != 0;
	return bad > 0;
}

static int many_servers(int count) {
	int bad = 0;
	for (int at = 0; at < count; at++)
		bad += own_port(AF_INET, SOCK_STREAM, "127.0.0.1", "127.0.0.1", 0) != 0;
	return bad > 0;
}

int main(int count, char **argument) {
	const char *way = count > 1 ? argument[1] : "nothing";
	const char *word = count > 2 ? argument[2] : "0";
	if (!strcmp(way, "thread")) return own_port(AF_INET, SOCK_STREAM, "127.0.0.1", "127.0.0.1", 0);
	if (!strcmp(way, "process")) return own_port(AF_INET, SOCK_STREAM, "127.0.0.1", "127.0.0.1", 1);
	if (!strcmp(way, "everywhere")) return own_port(AF_INET, SOCK_STREAM, "0.0.0.0", "127.0.0.1", 0);
	if (!strcmp(way, "asked anywhere")) return own_port(AF_INET, SOCK_STREAM, "127.0.0.1", "0.0.0.0", 0);
	if (!strcmp(way, "six")) return own_port(AF_INET6, SOCK_STREAM, "::1", "::1", 1);
	if (!strcmp(way, "four to six")) return from_four_to_six();
	if (!strcmp(way, "datagram")) return own_port(AF_INET, SOCK_DGRAM, "127.0.0.1", "127.0.0.1", 1);
	if (!strcmp(way, "datagram six")) return own_port(AF_INET6, SOCK_DGRAM, "::1", "::1", 0);
	if (!strcmp(way, "path")) {
		const char *name = count > 2 ? word : "door";
		return own_name(SOCK_STREAM, name, name, NULL);
	}
	if (!strcmp(way, "serve")) return serving(word);
	if (!strcmp(way, "knock")) return knocked(word);
	if (!strcmp(way, "link")) return own_name(SOCK_STREAM, "door", "link", NULL);
	if (!strcmp(way, "moved")) return own_name(SOCK_STREAM, "door", "moved", "moved");
	if (!strcmp(way, "abstract")) return own_name(SOCK_STREAM, word, word, NULL);
	if (!strcmp(way, "beside")) return beside(atoi(word));
	if (!strcmp(way, "handed in")) return handed_in(atoi(word));
	if (!strcmp(way, "bound after handed in")) return bound_after_it_was_handed_in(atoi(word));
	if (!strcmp(way, "out of its network")) return out_of_its_network(atoi(word));
	if (!strcmp(way, "waited")) return waited();
	if (!strcmp(way, "many")) return many(atoi(word));
	if (!strcmp(way, "many servers")) return many_servers(atoi(word));
	return NOT_SUPPORTED;
}
