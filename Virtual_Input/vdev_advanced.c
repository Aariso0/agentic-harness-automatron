/*
================================================================================
  UNIVERSAL LINUX VIRTUAL INPUT CONTROLLER (vdev_advanced.c)
================================================================================

  1. COMPILATION:
  ---------------
  # Native compilation:
  gcc -O2 vdev_advanced.c -o vdev_ad

  # Fully static compilation (portable across glibc/musl without dependencies):
  gcc -O2 -static vdev_advanced.c -o vdev

  2. COMPLETE COMMAND REFERENCE:
  ------------------------------
  MOUSE COMMANDS:
    sudo ./vdev move <x> <y>           # Absolute positioning (bounded to detected screen limits)
    sudo ./vdev rel <dx> <dy>          # Relative movement (universal fallback for X11/Wayland/TTY)
    sudo ./vdev hover <x> <y>          # Position cursor without clicking
    sudo ./vdev click <1|2|3>          # Instant click (1=Left, 2=Right, 3=Middle)
    sudo ./vdev dclick <1|2|3>         # Double click
    sudo ./vdev hold <1|2|3>           # Hold down mouse button (for manual dragging/selecting)
    sudo ./vdev release <1|2|3>        # Release held mouse button
    sudo ./vdev drag <x1> <y1> <x2> <y2> # Interpolated drag and drop sequence
    sudo ./vdev scroll <amount>        # Vertical scroll (+ value = Up, - value = Down)
    sudo ./vdev hscroll <amount>       # Horizontal scroll (+ value = Right, - value = Left)

  KEYBOARD COMMANDS:
    sudo ./vdev type "<string>"        # Type text string (a-z, A-Z, 0-9, space, enter, dot, minus)
    sudo ./vdev key <keycode>         # Press and release an explicit Linux input keycode
    sudo ./vdev combo2 <mod> <key>     # 2-Key combination (e.g. 29 46 = Ctrl+C)
    sudo ./vdev combo3 <m1> <m2> <k>   # 3-Key combination (e.g. 29 56 20 = Ctrl+Alt+T)

  3. COMMON KEYCODES (<linux/input-event-codes.h>):
  --------------------------------------------------
    KEY_ESC=1, KEY_1..0=2..11, KEY_BACKSPACE=14, KEY_TAB=15, KEY_ENTER=28
    KEY_LEFTCTRL=29, KEY_A..Z=30..50, KEY_LEFTSHIFT=42, KEY_LEFTALT=56, KEY_SPACE=57
    KEY_F1..F12=59..70, KEY_LEFTMETA(Win)=125, KEY_MUTE=113, KEY_VOLUMEDOWN=114, KEY_VOLUMEUP=115

  4. TROUBLESHOOTING (NO INPUT / SILENT FAILURE):
  ------------------------------------------------
  * Cause: Permission Denied or uinput driver not loaded
    Fix:  sudo modprobe uinput && sudo chmod 666 /dev/uinput
  * Cause: Wayland/GNOME compositor ignoring EV_ABS
    Fix:  Use relative movement mode ('rel') instead of absolute ('move').
  * Cause: Debugging event delivery
    Fix:  Run 'sudo evtest' in Terminal 1, select 'Universal-Full-Input-Device', 
          then execute commands from Terminal 2.
================================================================================
*/


#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <signal.h>
#include <errno.h>
#include <linux/uinput.h>
#include <linux/fb.h> // Required for dynamic framebuffer screen info ioctl

#define DEFAULT_WIDTH  1920
#define DEFAULT_HEIGHT 1080

typedef struct {
    int fd;
    int screen_width;
    int screen_height;
    int has_screen;
} InputDevice;

static InputDevice g_dev = {-1, DEFAULT_WIDTH, DEFAULT_HEIGHT, 0};

/* Detect Display Surface dynamically via Linux Framebuffer IOCTL */
void detect_screen_resolution(InputDevice *dev) {
    int fb_fd = open("/dev/fb0", O_RDONLY);
    if (fb_fd >= 0) {
        struct fb_var_screeninfo vinfo;
        if (ioctl(fb_fd, FBIOGET_VSCREENINFO, &vinfo) == 0) {
            dev->screen_width = vinfo.xres;
            dev->screen_height = vinfo.yres;
            dev->has_screen = 1;
        } else {
            // Fallback to standard defaults if ioctl fails
            dev->screen_width = DEFAULT_WIDTH;
            dev->screen_height = DEFAULT_HEIGHT;
            dev->has_screen = 1;
        }
        close(fb_fd);
    } else {
        // Fallback if framebuffer access is restricted by compositor/permissions
        dev->has_screen = 0;
        dev->screen_width = DEFAULT_WIDTH;
        dev->screen_height = DEFAULT_HEIGHT;
    }
}

// Forward declarations for kernel event helpers
int emit_evt(int fd, int type, int code, int val);
int sync_evt(int fd);

/* Safe Teardown & State Sanitization Handler */
void cleanup_and_exit(int sig) {
    if (g_dev.fd >= 0) {
        // Explicitly release all common modifier keys and mouse buttons before destroying device
        emit_evt(g_dev.fd, EV_KEY, BTN_LEFT, 0);
        emit_evt(g_dev.fd, EV_KEY, BTN_RIGHT, 0);
        emit_evt(g_dev.fd, EV_KEY, BTN_MIDDLE, 0);
        emit_evt(g_dev.fd, EV_KEY, KEY_LEFTSHIFT, 0);
        emit_evt(g_dev.fd, EV_KEY, KEY_LEFTCTRL, 0);
        emit_evt(g_dev.fd, EV_KEY, KEY_LEFTALT, 0);
        sync_evt(g_dev.fd);
        usleep(20000);

        ioctl(g_dev.fd, UI_DEV_DESTROY);
        close(g_dev.fd);
        g_dev.fd = -1;
    }
    if (sig != 0) exit(1);
}

/* Low-level Kernel Event Writer */
int emit_evt(int fd, int type, int code, int val) {
    struct input_event ie;
    memset(&ie, 0, sizeof(ie));
    ie.type = type;
    ie.code = code;
    ie.value = val;
    return (write(fd, &ie, sizeof(ie)) < 0) ? -1 : 0;
}

int sync_evt(int fd) {
    return emit_evt(fd, EV_SYN, SYN_REPORT, 0);
}

/* Initialize Virtual Input Hardware Subsystem */
int init_virtual_device(InputDevice *dev) {
    dev->fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK);
    if (dev->fd < 0) {
        perror("[ERROR] Failed to open /dev/uinput");
        return -1;
    }

    ioctl(dev->fd, UI_SET_EVBIT, EV_KEY);
    ioctl(dev->fd, UI_SET_EVBIT, EV_REL);
    ioctl(dev->fd, UI_SET_EVBIT, EV_ABS);
    ioctl(dev->fd, UI_SET_EVBIT, EV_SYN);

    /* Mouse Capabilities */
    ioctl(dev->fd, UI_SET_KEYBIT, BTN_LEFT);
    ioctl(dev->fd, UI_SET_KEYBIT, BTN_RIGHT);
    ioctl(dev->fd, UI_SET_KEYBIT, BTN_MIDDLE);
    ioctl(dev->fd, UI_SET_RELBIT, REL_X);
    ioctl(dev->fd, UI_SET_RELBIT, REL_Y);
    ioctl(dev->fd, UI_SET_RELBIT, REL_WHEEL);
    ioctl(dev->fd, UI_SET_RELBIT, REL_HWHEEL);

    /* Absolute Bounded Coordinates */
    ioctl(dev->fd, UI_SET_ABSBIT, ABS_X);
    ioctl(dev->fd, UI_SET_ABSBIT, ABS_Y);

    /* Full Keyboard Range Register */
    for (int k = KEY_ESC; k <= KEY_MICMUTE; k++) {
        ioctl(dev->fd, UI_SET_KEYBIT, k);
    }

    struct uinput_setup usetup;
    memset(&usetup, 0, sizeof(usetup));
    usetup.id.bustype = BUS_USB;
    usetup.id.vendor  = 0x1234;
    usetup.id.product = 0x5678;
    strncpy(usetup.name, "Universal-Full-Input-Device", UINPUT_MAX_NAME_SIZE - 1);

    struct uinput_abs_setup abs_x = {.code = ABS_X, .absinfo = {.minimum = 0, .maximum = dev->screen_width}};
    struct uinput_abs_setup abs_y = {.code = ABS_Y, .absinfo = {.minimum = 0, .maximum = dev->screen_height}};

    if (ioctl(dev->fd, UI_DEV_SETUP, &usetup) < 0 ||
        ioctl(dev->fd, UI_ABS_SETUP, &abs_x) < 0 ||
        ioctl(dev->fd, UI_ABS_SETUP, &abs_y) < 0 ||
        ioctl(dev->fd, UI_DEV_CREATE) < 0) {
        close(dev->fd);
        return -1;
    }

    usleep(150000); // Allow OS device tree enumeration
    return 0;
}

/* Helper Functions */
int get_button_code(int btn) {
    return (btn == 2) ? BTN_RIGHT : (btn == 3) ? BTN_MIDDLE : BTN_LEFT;
}

void mouse_move_abs(InputDevice *dev, int x, int y) {
    if (x < 0) x = 0;
    if (x > dev->screen_width) x = dev->screen_width;
    if (y < 0) y = 0;
    if (y > dev->screen_height) y = dev->screen_height;

    emit_evt(dev->fd, EV_ABS, ABS_X, x);
    emit_evt(dev->fd, EV_ABS, ABS_Y, y);
    sync_evt(dev->fd);
}

void mouse_move_rel(int fd, int dx, int dy) {
    emit_evt(fd, EV_REL, REL_X, dx);
    emit_evt(fd, EV_REL, REL_Y, dy);
    sync_evt(fd);
}

void mouse_click(int fd, int btn) {
    int code = get_button_code(btn);
    emit_evt(fd, EV_KEY, code, 1);
    sync_evt(fd);
    usleep(15000);
    emit_evt(fd, EV_KEY, code, 0);
    sync_evt(fd);
}

void mouse_double_click(int fd, int btn) {
    mouse_click(fd, btn);
    usleep(80000);
    mouse_click(fd, btn);
}

void mouse_hold(int fd, int btn) {
    emit_evt(fd, EV_KEY, get_button_code(btn), 1);
    sync_evt(fd);
}

void mouse_release(int fd, int btn) {
    emit_evt(fd, EV_KEY, get_button_code(btn), 0);
    sync_evt(fd);
}

void mouse_scroll(int fd, int amount, int is_horizontal) {
    int axis = is_horizontal ? REL_HWHEEL : REL_WHEEL;
    emit_evt(fd, EV_REL, axis, amount);
    sync_evt(fd);
}

void mouse_drag_and_drop(InputDevice *dev, int x1, int y1, int x2, int y2) {
    mouse_move_abs(dev, x1, y1);
    usleep(50000);
    mouse_hold(dev->fd, 1);
    usleep(100000);

    int steps = 25;
    for (int i = 0; i <= steps; i++) {
        int cx = x1 + (x2 - x1) * i / steps;
        int cy = y1 + (y2 - y1) * i / steps;
        mouse_move_abs(dev, cx, cy);
        usleep(10000);
    }

    mouse_release(dev->fd, 1);
}

int char_to_key(char c) {
    switch(c){
        case 'a': return KEY_A;
        case 'b': return KEY_B;
        case 'c': return KEY_C;
        case 'd': return KEY_D;
        case 'e': return KEY_E;
        case 'f': return KEY_F;
        case 'g': return KEY_G;
        case 'h': return KEY_H;
        case 'i': return KEY_I;
        case 'j': return KEY_J;
        case 'k': return KEY_K;
        case 'l': return KEY_L;
        case 'm': return KEY_M;
        case 'n': return KEY_N;
        case 'o': return KEY_O;
        case 'p': return KEY_P;
        case 'q': return KEY_Q;
        case 'r': return KEY_R;
        case 's': return KEY_S;
        case 't': return KEY_T;
        case 'u': return KEY_U;
        case 'v': return KEY_V;
        case 'w': return KEY_W;
        case 'x': return KEY_X;
        case 'y': return KEY_Y;
        case 'z': return KEY_Z;

        case 'A': return KEY_A;
        case 'B': return KEY_B;
        case 'C': return KEY_C;
        case 'D': return KEY_D;
        case 'E': return KEY_E;
        case 'F': return KEY_F;
        case 'G': return KEY_G;
        case 'H': return KEY_H;
        case 'I': return KEY_I;
        case 'J': return KEY_J;
        case 'K': return KEY_K;
        case 'L': return KEY_L;
        case 'M': return KEY_M;
        case 'N': return KEY_N;
        case 'O': return KEY_O;
        case 'P': return KEY_P;
        case 'Q': return KEY_Q;
        case 'R': return KEY_R;
        case 'S': return KEY_S;
        case 'T': return KEY_T;
        case 'U': return KEY_U;
        case 'V': return KEY_V;
        case 'W': return KEY_W;
        case 'X': return KEY_X;
        case 'Y': return KEY_Y;
        case 'Z': return KEY_Z;
        
        case '0': return KEY_0;
        case '1': return KEY_1;
        case '2': return KEY_2;
        case '3': return KEY_3;
        case '4': return KEY_4;
        case '5': return KEY_5;
        case '6': return KEY_6;
        case '7': return KEY_7;
        case '8': return KEY_8;
        case '9': return KEY_9;

        case ' ': return KEY_SPACE;
        case '\n': return KEY_ENTER;
        case '\t': return KEY_TAB;

        case '.': return KEY_DOT;
        case ',': return KEY_COMMA;
        case '-': case '_' : return KEY_MINUS;
        case '=': case '+': return KEY_EQUAL;
        case ';': case ':': return KEY_SEMICOLON;
        case '\'': case '"': return KEY_APOSTROPHE;
        case '/': case '?': return KEY_SLASH;
        case '\\': case '|': return KEY_BACKSLASH;
        case '`': case '~': return KEY_GRAVE;
        case '[': case '{': return KEY_LEFTBRACE;
        case ']': case '}': return KEY_RIGHTBRACE;

        case '!': return KEY_1;
        case '@': return KEY_2;
        case '#': return KEY_3;
        case '$': return KEY_4;
        case '%': return KEY_5;
        case '^': return KEY_6;
        case '&': return KEY_7;
        case '*': return KEY_8;
        case '(': return KEY_9;
        case ')': return KEY_0; 
        
        default: return -1; // Unsupported character
    }
}

void type_string(int fd, const char *str) {
    emit_evt(fd, EV_KEY, KEY_LEFTSHIFT, 0); // Ensure shift is released at start
    sync_evt(fd);

    while (*str) {
        int k = char_to_key(*str);
        if (k != -1) {
            char c = *str;
            int needs_shift = 0;

            if (c >= 'A' && c <= 'Z'){
                needs_shift = 1;
            }
            else if (c == '!' || c == '@' || c == '#' || c == '$' || c == '%' || 
                     c == '^' || c == '&' || c == '*' || c == '(' || c == ')' ||
                     c == '_' || c == '+' || c == '{' || c == '}' || c == '|' ||
                     c == ':' || c == '"' || c == '<' || c == '>' || c == '?') {
                needs_shift = 1;
            }

            if (needs_shift) {
                emit_evt(fd, EV_KEY, KEY_LEFTSHIFT, 1);
                sync_evt(fd);
                usleep(10000);
            }

            emit_evt(fd, EV_KEY, k, 1);
            sync_evt(fd);
            usleep(10000);

            emit_evt(fd, EV_KEY, k, 0);
            sync_evt(fd);
            usleep(10000);

            if (needs_shift) {
                emit_evt(fd, EV_KEY, KEY_LEFTSHIFT, 0);
                sync_evt(fd);
                usleep(10000);
            }
        }
        str++;
    }
    emit_evt(fd, EV_KEY, KEY_LEFTSHIFT, 0); // Ensure shift is released at end
    sync_evt(fd);
}

void press_single_key(int fd, int key) {
    emit_evt(fd, EV_KEY, key, 1);
    sync_evt(fd);
    usleep(15000);
    emit_evt(fd, EV_KEY, key, 0);
    sync_evt(fd);
}

void send_combo2(int fd, int mod, int key) {
    emit_evt(fd, EV_KEY, mod, 1); sync_evt(fd); usleep(10000);
    emit_evt(fd, EV_KEY, key, 1); sync_evt(fd); usleep(10000);
    emit_evt(fd, EV_KEY, key, 0);
    emit_evt(fd, EV_KEY, mod, 0); sync_evt(fd);
}

void send_combo3(int fd, int mod1, int mod2, int key) {
    emit_evt(fd, EV_KEY, mod1, 1); sync_evt(fd); usleep(10000);
    emit_evt(fd, EV_KEY, mod2, 1); sync_evt(fd); usleep(10000);
    emit_evt(fd, EV_KEY, key,  1); sync_evt(fd); usleep(10000);
    emit_evt(fd, EV_KEY, key,  0);
    emit_evt(fd, EV_KEY, mod2, 0);
    emit_evt(fd, EV_KEY, mod1, 0); sync_evt(fd);
}

int main(int argc, char *argv[]) {
    signal(SIGINT, cleanup_and_exit);
    signal(SIGTERM, cleanup_and_exit);

    detect_screen_resolution(&g_dev);

    if (init_virtual_device(&g_dev) < 0) return 1;

    if (argc < 2) {
        printf("Usage error. Run ./vdev without arguments to review commands in header.\n");
        return 0;
    }

    /* Command Dispatch Router */
    if (!strcmp(argv[1], "move") && argc == 4)        mouse_move_abs(&g_dev, atoi(argv[2]), atoi(argv[3]));
    else if (!strcmp(argv[1], "rel") && argc == 4)    mouse_move_rel(g_dev.fd, atoi(argv[2]), atoi(argv[3]));
    else if (!strcmp(argv[1], "hover") && argc == 4)  mouse_move_abs(&g_dev, atoi(argv[2]), atoi(argv[3]));
    else if (!strcmp(argv[1], "click") && argc == 3)  mouse_click(g_dev.fd, atoi(argv[2]));
    else if (!strcmp(argv[1], "dclick") && argc == 3) mouse_double_click(g_dev.fd, atoi(argv[2]));
    else if (!strcmp(argv[1], "hold") && argc == 3)    mouse_hold(g_dev.fd, atoi(argv[2]));
    else if (!strcmp(argv[1], "release") && argc == 3) mouse_release(g_dev.fd, atoi(argv[2]));
    else if (!strcmp(argv[1], "drag") && argc == 6)    mouse_drag_and_drop(&g_dev, atoi(argv[2]), atoi(argv[3]), atoi(argv[4]), atoi(argv[5]));
    else if (!strcmp(argv[1], "scroll") && argc == 3)   mouse_scroll(g_dev.fd, atoi(argv[2]), 0);
    else if (!strcmp(argv[1], "hscroll") && argc == 3)  mouse_scroll(g_dev.fd, atoi(argv[2]), 1);
    else if (!strcmp(argv[1], "type") && argc == 3)    type_string(g_dev.fd, argv[2]);
    else if (!strcmp(argv[1], "key") && argc == 3)     press_single_key(g_dev.fd, atoi(argv[2]));
    else if (!strcmp(argv[1], "combo2") && argc == 4)  send_combo2(g_dev.fd, atoi(argv[2]), atoi(argv[3]));
    else if (!strcmp(argv[1], "combo3") && argc == 5)  send_combo3(g_dev.fd, atoi(argv[2]), atoi(argv[3]), atoi(argv[4]));
    else printf("Unknown or incomplete command. Refer to comment block at file top.\n");

    cleanup_and_exit(0);
    return 0;
}
