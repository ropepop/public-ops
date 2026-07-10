#define _GNU_SOURCE

#include <errno.h>
#include <fcntl.h>
#include <linux/input.h>
#include <linux/uinput.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define REGISTRATION_TIMEOUT_MS 1500
#define REGISTRATION_POLL_MS 10
#define FOCUS_SETTLE_MS 300
#define VALUE_SETTLE_MS 100
#define CLEAR_KEY_COUNT 8
#define MAX_DIGITS 8
#define MAX_EVENTS ((1 + CLEAR_KEY_COUNT + MAX_DIGITS + 1) * 4)

static int keyboard_fd = -1;
static bool keyboard_created = false;

static void sleep_millis(long millis) {
  struct timespec requested = {
    .tv_sec = millis / 1000,
    .tv_nsec = (millis % 1000) * 1000000L,
  };
  while (nanosleep(&requested, &requested) != 0 && errno == EINTR) {
  }
}

static void destroy_keyboard(void) {
  if (keyboard_fd >= 0) {
    if (keyboard_created) {
      ioctl(keyboard_fd, UI_DEV_DESTROY);
    }
    close(keyboard_fd);
    keyboard_fd = -1;
    keyboard_created = false;
  }
}

static void handle_signal(int signal_number) {
  destroy_keyboard();
  _exit(128 + signal_number);
}

static bool parse_coordinate(const char *value, int *coordinate) {
  char *end = NULL;
  errno = 0;
  long parsed = strtol(value, &end, 10);
  if (errno != 0 || end == value || *end != '\0' || parsed < 0 || parsed > 10000) {
    return false;
  }
  *coordinate = (int)parsed;
  return true;
}

static int read_digits(char digits[MAX_DIGITS + 1]) {
  char input[32];
  ssize_t size = read(STDIN_FILENO, input, sizeof(input) - 1);
  if (size <= 0) {
    return -1;
  }
  input[size] = '\0';
  size_t length = strcspn(input, "\r\n");
  if (length < 2 || length > MAX_DIGITS) {
    return -1;
  }
  for (size_t index = 0; index < length; index++) {
    if (input[index] < '0' || input[index] > '9') {
      return -1;
    }
    digits[index] = input[index];
  }
  digits[length] = '\0';
  memset(input, 0, sizeof(input));
  return (int)length;
}

static bool configure_key(int key_code) {
  return ioctl(keyboard_fd, UI_SET_KEYBIT, key_code) == 0;
}

static const int digit_key_codes[] = {
  KEY_0, KEY_1, KEY_2, KEY_3, KEY_4, KEY_5, KEY_6, KEY_7, KEY_8, KEY_9,
};

static bool create_keyboard(char device_name[UINPUT_MAX_NAME_SIZE]) {
  keyboard_fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK | O_CLOEXEC);
  if (keyboard_fd < 0) {
    return false;
  }
  if (ioctl(keyboard_fd, UI_SET_EVBIT, EV_KEY) != 0) {
    return false;
  }
  for (size_t index = 0; index < sizeof(digit_key_codes) / sizeof(digit_key_codes[0]); index++) {
    if (!configure_key(digit_key_codes[index])) {
      return false;
    }
  }
  if (!configure_key(KEY_BACKSPACE) || !configure_key(KEY_END) || !configure_key(KEY_TAB)) {
    return false;
  }

  struct uinput_setup setup;
  memset(&setup, 0, sizeof(setup));
  snprintf(device_name, UINPUT_MAX_NAME_SIZE, "Ticket Root Keyboard %d", getpid());
  snprintf(setup.name, UINPUT_MAX_NAME_SIZE, "%s", device_name);
  setup.id.bustype = BUS_USB;
  setup.id.vendor = 0x18d1;
  setup.id.product = 0x57c8;
  setup.id.version = 1;
  if (ioctl(keyboard_fd, UI_DEV_SETUP, &setup) != 0 || ioctl(keyboard_fd, UI_DEV_CREATE) != 0) {
    return false;
  }
  keyboard_created = true;
  return true;
}

static bool keyboard_registered(const char *device_name) {
  char contents[16384];
  for (int elapsed = 0; elapsed < REGISTRATION_TIMEOUT_MS; elapsed += REGISTRATION_POLL_MS) {
    int fd = open("/proc/bus/input/devices", O_RDONLY | O_CLOEXEC);
    if (fd >= 0) {
      ssize_t size = read(fd, contents, sizeof(contents) - 1);
      close(fd);
      if (size > 0) {
        contents[size] = '\0';
        if (strstr(contents, device_name) != NULL) {
          return true;
        }
      }
    }
    sleep_millis(REGISTRATION_POLL_MS);
  }
  return false;
}

static bool run_input_tap(int x, int y) {
  char x_value[16];
  char y_value[16];
  snprintf(x_value, sizeof(x_value), "%d", x);
  snprintf(y_value, sizeof(y_value), "%d", y);
  pid_t child = fork();
  if (child < 0) {
    return false;
  }
  if (child == 0) {
    execl("/system/bin/input", "input", "tap", x_value, y_value, (char *)NULL);
    _exit(127);
  }
  int status = 0;
  while (waitpid(child, &status, 0) < 0) {
    if (errno != EINTR) {
      return false;
    }
  }
  return WIFEXITED(status) && WEXITSTATUS(status) == 0;
}

static void append_event(struct input_event events[MAX_EVENTS], int *count, int type, int code, int value) {
  struct input_event event;
  memset(&event, 0, sizeof(event));
  event.type = (__u16)type;
  event.code = (__u16)code;
  event.value = value;
  events[(*count)++] = event;
}

static void append_key(struct input_event events[MAX_EVENTS], int *count, int key_code) {
  append_event(events, count, EV_KEY, key_code, 1);
  append_event(events, count, EV_SYN, SYN_REPORT, 0);
  append_event(events, count, EV_KEY, key_code, 0);
  append_event(events, count, EV_SYN, SYN_REPORT, 0);
}

static int digit_key_code(char digit) {
  return digit_key_codes[digit - '0'];
}

static bool inject_value(const char *digits, int digit_count) {
  struct input_event events[MAX_EVENTS];
  int event_count = 0;
  append_key(events, &event_count, KEY_END);
  for (int index = 0; index < CLEAR_KEY_COUNT; index++) {
    append_key(events, &event_count, KEY_BACKSPACE);
  }
  for (int index = 0; index < digit_count; index++) {
    append_key(events, &event_count, digit_key_code(digits[index]));
  }
  // Move focus out of the text field before the temporary hardware keyboard disappears. This
  // prevents Android from opening the software keyboard; activation remains a separate root tap.
  append_key(events, &event_count, KEY_TAB);

  const unsigned char *cursor = (const unsigned char *)events;
  size_t remaining = (size_t)event_count * sizeof(struct input_event);
  while (remaining > 0) {
    ssize_t written = write(keyboard_fd, cursor, remaining);
    if (written < 0) {
      if (errno == EINTR) {
        continue;
      }
      return false;
    }
    cursor += written;
    remaining -= (size_t)written;
  }
  return true;
}

int main(int argc, char **argv) {
  int input_x = -1;
  int input_y = -1;
  for (int index = 1; index < argc; index++) {
    if (strcmp(argv[index], "--input-x") == 0 && index + 1 < argc) {
      if (!parse_coordinate(argv[++index], &input_x)) {
        return 40;
      }
    } else if (strcmp(argv[index], "--input-y") == 0 && index + 1 < argc) {
      if (!parse_coordinate(argv[++index], &input_y)) {
        return 40;
      }
    } else {
      return 40;
    }
  }
  if (input_x < 0 || input_y < 0) {
    return 40;
  }

  char digits[MAX_DIGITS + 1];
  memset(digits, 0, sizeof(digits));
  int digit_count = read_digits(digits);
  if (digit_count < 0) {
    return 41;
  }

  signal(SIGTERM, handle_signal);
  signal(SIGINT, handle_signal);
  signal(SIGHUP, handle_signal);
  atexit(destroy_keyboard);

  char device_name[UINPUT_MAX_NAME_SIZE];
  memset(device_name, 0, sizeof(device_name));
  if (!create_keyboard(device_name)) {
    return 42;
  }
  if (!keyboard_registered(device_name)) {
    return 50;
  }
  if (!run_input_tap(input_x, input_y)) {
    return 44;
  }
  sleep_millis(FOCUS_SETTLE_MS);
  if (!inject_value(digits, digit_count)) {
    return 51;
  }
  memset(digits, 0, sizeof(digits));
  sleep_millis(VALUE_SETTLE_MS);
  return 0;
}
