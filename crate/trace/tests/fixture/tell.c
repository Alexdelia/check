#include <string.h>
#include <unistd.h>

int main(int count, char **argument_list) {
	for (int at = 1; at < count; at++) {
		size_t length = strlen(argument_list[at]);
		if (write(2, argument_list[at], length) != (ssize_t)length) {
			return 1;
		}
	}
	return 0;
}
