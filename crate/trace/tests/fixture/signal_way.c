#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#include <asm/sockios.h>

#define HAS_LOST_A_LOOK 7
#define NOT_KNOWN 9

static pthread_t looker;
static int sent_signal;
static volatile int is_over;

static void ignored(int signal) { (void)signal; }

static void handle(int signal, int flag) {
	struct sigaction action = {.sa_handler = ignored, .sa_flags = flag};
	sigaction(signal, &action, NULL);
}

static int looked(int look_count) {
	struct stat found;
	int answer = 0;
	for (int at = 0; at < look_count && !answer; at++)
		if (stat("input", &found) < 0) answer = errno == EINTR ? HAS_LOST_A_LOOK : 1;
	is_over = 1;
	return answer;
}

static void *send_all_the_time(void *nothing) {
	while (!is_over) {
		pthread_kill(looker, sent_signal);
		usleep(50);
	}
	return nothing;
}

static void *start_all_the_time(void *nothing) {
	while (!is_over) {
		pid_t child = fork();
		if (child == 0) _exit(0);
		waitpid(child, NULL, 0);
	}
	return nothing;
}

static int beside(void *(*act)(void *), int look_count) {
	pthread_t thread;
	looker = pthread_self();
	pthread_create(&thread, NULL, act, NULL);
	int answer = looked(look_count);
	pthread_join(thread, NULL);
	return answer;
}

static int under_sent(int signal, int flag, int look_count) {
	sent_signal = signal;
	handle(signal, flag);
	return beside(send_all_the_time, look_count);
}

static int under_timer(int which, int signal, int flag, int look_count) {
	struct itimerval timer = {{0, 100}, {0, 100}};
	handle(signal, flag);
	setitimer(which, &timer, NULL);
	int answer = looked(look_count);
	memset(&timer, 0, sizeof timer);
	setitimer(which, &timer, NULL);
	return answer;
}

static int under_event(int signal, int flag, int look_count) {
	struct sigevent event = {.sigev_notify = SIGEV_SIGNAL, .sigev_signo = signal};
	struct itimerspec time = {{0, 100000}, {0, 100000}};
	timer_t timer;
	handle(signal, flag);
	if (timer_create(CLOCK_MONOTONIC, &event, &timer)) return NOT_KNOWN;
	timer_settime(timer, 0, &time, NULL);
	int answer = looked(look_count);
	timer_delete(timer);
	return answer;
}

static int pipe_end[2];

static void *write_all_the_time(void *nothing) {
	while (!is_over) {
		if (write(pipe_end[1], "x", 1) != 1) break;
		usleep(50);
	}
	return nothing;
}

static int under_file(int signal, int flag, int look_count) {
	if (pipe(pipe_end)) return NOT_KNOWN;
	handle(signal, flag);
	fcntl(pipe_end[0], F_SETOWN, getpid());
	fcntl(pipe_end[0], F_SETSIG, signal);
	fcntl(pipe_end[0], F_SETFL, O_ASYNC | O_NONBLOCK);
	fcntl(pipe_end[1], F_SETFL, O_NONBLOCK);
	return beside(write_all_the_time, look_count);
}

static int under_owner(int is_by_call, int flag, int look_count) {
	int owner = getpid();
	if (socketpair(AF_UNIX, SOCK_STREAM, 0, pipe_end)) return NOT_KNOWN;
	handle(SIGIO, flag);
	if (is_by_call ? ioctl(pipe_end[0], FIOSETOWN, &owner) : fcntl(pipe_end[0], F_SETOWN, owner)) return NOT_KNOWN;
	fcntl(pipe_end[0], F_SETFL, O_ASYNC | O_NONBLOCK);
	fcntl(pipe_end[1], F_SETFL, O_NONBLOCK);
	return beside(write_all_the_time, look_count);
}

static int ended_by_a_signal(int child_count) {
	int bad = 0;
	for (int at = 0; at < child_count; at++) {
		pid_t child = fork();
		if (child == 0) {
			is_over = 0;
			while (!looked(1000)) {
			}
			_exit(0);
		}
		usleep(200 + at * 37 % 500);
		int status = 0;
		kill(child, SIGTERM);
		waitpid(child, &status, 0);
		bad += !WIFSIGNALED(status);
	}
	return bad > 0;
}

static int keyboard;

static void *press_all_the_time(void *nothing) {
	while (!is_over) {
		if (write(keyboard, "\003", 1) != 1) break;
		usleep(50);
	}
	return nothing;
}

static int under_terminal(int flag, int look_count) {
	keyboard = posix_openpt(O_RDWR | O_NOCTTY);
	if (keyboard < 0 || grantpt(keyboard) || unlockpt(keyboard)) return NOT_KNOWN;
	pid_t child = fork();
	if (child == 0) {
		setsid();
		if (open(ptsname(keyboard), O_RDWR) < 0) _exit(NOT_KNOWN);
		handle(SIGINT, flag);
		_exit(beside(press_all_the_time, look_count));
	}
	int status = 0;
	waitpid(child, &status, 0);
	return WIFEXITED(status) ? WEXITSTATUS(status) : 1;
}

static int handled_in_another_process(int child_count) {
	handle(SIGTERM, 0);
	for (int at = 0; at < child_count; at++) {
		pid_t child = fork();
		if (child == 0) {
			signal(SIGTERM, SIG_DFL);
			close(open("ready", O_CREAT | O_WRONLY, 0644));
			for (;;) looked(1000);
		}
		while (access("ready", F_OK)) {
		}
		unlink("ready");
		kill(child, SIGTERM);
		waitpid(child, NULL, 0);
	}
	return 0;
}

int main(int count, char **argument) {
	const char *way = count > 1 ? argument[1] : "nothing";
	int flag = count > 2 && !strcmp(argument[2], "goes on") ? SA_RESTART : 0;
	int look_count = count > 3 ? atoi(argument[3]) : 1000;
	if (!strcmp(way, "alarm")) return under_timer(ITIMER_REAL, SIGALRM, flag, look_count);
	if (!strcmp(way, "profile")) return under_timer(ITIMER_PROF, SIGPROF, flag, look_count);
	if (!strcmp(way, "profile of a thread")) return under_sent(SIGPROF, flag, look_count);
	if (!strcmp(way, "urgent")) return under_sent(SIGURG, flag, look_count);
	if (!strcmp(way, "user")) return under_sent(SIGUSR1, flag, look_count);
	if (!strcmp(way, "terminate")) return under_sent(SIGTERM, flag, look_count);
	if (!strcmp(way, "interrupt")) return under_sent(SIGINT, flag, look_count);
	if (!strcmp(way, "quit")) return under_sent(SIGQUIT, flag, look_count);
	if (!strcmp(way, "real time")) return under_sent(SIGRTMIN + 1, flag, look_count);
	if (!strcmp(way, "event")) return under_event(SIGRTMIN + 2, flag, look_count);
	if (!strcmp(way, "file")) return under_file(SIGRTMIN + 3, flag, look_count);
	if (!strcmp(way, "child")) {
		handle(SIGCHLD, flag);
		return beside(start_all_the_time, look_count);
	}
	if (!strcmp(way, "owner")) return under_owner(0, flag, look_count);
	if (!strcmp(way, "owner by call")) return under_owner(1, flag, look_count);
	if (!strcmp(way, "virtual")) return under_timer(ITIMER_VIRTUAL, SIGVTALRM, flag, look_count);
	if (!strcmp(way, "terminal")) return under_terminal(flag, look_count);
	if (!strcmp(way, "elsewhere")) return handled_in_another_process(look_count);
	if (!strcmp(way, "ended")) return ended_by_a_signal(look_count);
	return NOT_KNOWN;
}
