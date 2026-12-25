#if defined(__x86_64__)
#define CALL "syscall"
#define EXIT 60
#define OPEN 2
#define READ 0
static long call(long number, long first, long second, long third) {
	long answer;
	__asm__ volatile(CALL : "=a"(answer) : "a"(number), "D"(first), "S"(second), "d"(third)
					 : "rcx", "r11", "memory");
	return answer;
}
#elif defined(__i386__)
#define CALL "int $0x80"
#define EXIT 1
#define OPEN 5
#define READ 3
static long call(long number, long first, long second, long third) {
	long answer;
	__asm__ volatile(CALL : "=a"(answer) : "a"(number), "b"(first), "c"(second), "d"(third)
					 : "memory");
	return answer;
}
#endif

void _start(void) {
	static char first;
	long file = call(OPEN, (long)"input", 0, 0);
	call(READ, file, (long)&first, 1);
	call(EXIT, first == 'g' ? 0 : 1, 0, 0);
}
