/* The guest's daemon of M61: answers TamXOs' requests over vsock port 5000, works on the shared memory of the ivshmem-like device, since M64a streams answers frame by frame and since M64b plays video into a ring in the shared memory, with its sound into the ring or the guest's ALSA device. */
#include <arpa/inet.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <linux/vm_sockets.h>
#include <linux/fb.h>
#include <linux/kd.h>
#include <sys/ioctl.h>
#include <sys/sysmacros.h>

/* The port TamXOs connects to, the largest request, the largest answer of run. */
#define TAMXD_PORT 5000
#define TAMXD_REQ_MAX 65532
#define TAMXD_RUN_MAX 60000
#define TAMXD_ANSWER_MAX 65536
/* The seconds a connection may stay silent before the daemon closes it, so an asker that went away cannot hold it. */
#define TAMXD_IDLE_SECONDS 10
/* The milliseconds a server in the guest may take for its first byte and between later ones, and the seconds a stalled reader on TamXOs' side may hold a frame. */
#ifndef TAMXD_FIRST_MS
#define TAMXD_FIRST_MS 120000
#define TAMXD_NEXT_MS 30000
#endif
#define TAMXD_SEND_SECONDS 30
/* The largest header block of an HTTP response. */
#define TAMXD_HEAD_MAX 16384

static unsigned char req[TAMXD_REQ_MAX + 1];
static char answer[TAMXD_ANSWER_MAX];
static volatile unsigned char *shm;
static size_t shm_size;

/* Reads exactly n bytes; 0 on success, -1 at the end of the stream or on an error. */
static int read_all(int fd, void *buf, size_t n)
{
    unsigned char *p = buf;
    while (n > 0) {
        ssize_t r = read(fd, p, n);
        if (r < 0 && errno == EINTR)
            continue;
        if (r <= 0)
            return -1;
        p += r;
        n -= (size_t)r;
    }
    return 0;
}

/* Writes exactly n bytes; 0 on success, -1 on an error. */
static int write_all(int fd, const void *buf, size_t n)
{
    const unsigned char *p = buf;
    while (n > 0) {
        ssize_t r = write(fd, p, n);
        if (r < 0 && errno == EINTR)
            continue;
        if (r <= 0)
            return -1;
        p += r;
        n -= (size_t)r;
    }
    return 0;
}

/* Sends one answer framed as a 4-byte little-endian length and the bytes. */
static int send_answer(int fd, const char *text, size_t n)
{
    unsigned char head[4] = { n & 0xFF, (n >> 8) & 0xFF, (n >> 16) & 0xFF, (n >> 24) & 0xFF };
    if (write_all(fd, head, 4) != 0)
        return -1;
    return write_all(fd, text, n);
}

/* Reads a sysfs file of one hexadecimal number such as 0x1af4; -1 when it cannot be read. */
static long read_hex(const char *path)
{
    char buf[32];
    int fd = open(path, O_RDONLY);
    if (fd < 0)
        return -1;
    ssize_t r = read(fd, buf, sizeof buf - 1);
    close(fd);
    if (r <= 0)
        return -1;
    buf[r] = 0;
    return strtol(buf, NULL, 16);
}

/* Maps the file at path read and write as the shared memory; 0 on success. */
static int shm_map_file(const char *path, int flags)
{
    int fd = open(path, flags);
    if (fd < 0)
        return -1;
    struct stat st;
    if (fstat(fd, &st) != 0 || st.st_size <= 0) {
        fprintf(stderr, "tamxd: %s has no size\n", path);
        close(fd);
        return -1;
    }
    void *m = mmap(NULL, (size_t)st.st_size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
    close(fd);
    if (m == MAP_FAILED) {
        perror("tamxd: mmap");
        return -1;
    }
    shm = m;
    shm_size = (size_t)st.st_size;
    return 0;
}

/* Maps BAR2 of the PCI device 1af4:1110 once, write-combining through resource2_wc when sysfs offers it, or the regular file TAMXD_SHM names in test mode; 0 when the shared memory is mapped. */
static int shm_open_bar(void)
{
    if (shm != NULL)
        return 0;
    const char *test = getenv("TAMXD_SHM");
    if (test != NULL && test[0] != 0) {
        if (shm_map_file(test, O_RDWR) != 0) {
            perror("tamxd: TAMXD_SHM");
            return -1;
        }
        return 0;
    }
    DIR *d = opendir("/sys/bus/pci/devices");
    if (d == NULL) {
        perror("tamxd: /sys/bus/pci/devices");
        return -1;
    }
    struct dirent *e;
    char path[512];
    int r = -1;
    while ((e = readdir(d)) != NULL) {
        if (e->d_name[0] == '.')
            continue;
        snprintf(path, sizeof path, "/sys/bus/pci/devices/%s/vendor", e->d_name);
        if (read_hex(path) != 0x1af4)
            continue;
        snprintf(path, sizeof path, "/sys/bus/pci/devices/%s/device", e->d_name);
        if (read_hex(path) != 0x1110)
            continue;
        snprintf(path, sizeof path, "/sys/bus/pci/devices/%s/resource2_wc", e->d_name);
        if (access(path, F_OK) == 0 && shm_map_file(path, O_RDWR) == 0) {
            r = 0;
            break;
        }
        snprintf(path, sizeof path, "/sys/bus/pci/devices/%s/resource2", e->d_name);
        if (shm_map_file(path, O_RDWR | O_SYNC) == 0)
            r = 0;
        else
            perror("tamxd: resource2");
        break;
    }
    closedir(d);
    return r;
}

/* Parses the decimal words after a command into v; how many it found. */
static int parse_numbers(const char *s, unsigned long long *v, int max)
{
    int n = 0;
    while (n < max) {
        while (*s == ' ')
            s++;
        if (*s < '0' || *s > '9')
            break;
        char *end;
        v[n++] = strtoull(s, &end, 10);
        s = end;
    }
    return n;
}

/* Puts the line uname -a prints into answer; its length. */
static size_t do_uname(void)
{
    struct utsname u;
    if (uname(&u) != 0)
        return (size_t)snprintf(answer, sizeof answer, "error: uname failed");
    return (size_t)snprintf(answer, sizeof answer, "%s %s %s %s %s GNU/Linux", u.sysname, u.nodename, u.release, u.version, u.machine);
}

/* Puts the current time as date prints it into answer; its length. */
static size_t do_date(void)
{
    time_t t = time(NULL);
    struct tm tm;
    localtime_r(&t, &tm);
    size_t n = strftime(answer, sizeof answer, "%a %b %e %H:%M:%S %Z %Y", &tm);
    if (n == 0)
        return (size_t)snprintf(answer, sizeof answer, "error: date failed");
    return n;
}

/* Runs the command through the shell and puts its output, cut at TAMXD_RUN_MAX bytes, into answer; its length. */
static size_t do_run(const char *cmd)
{
    FILE *f = popen(cmd, "r");
    if (f == NULL)
        return (size_t)snprintf(answer, sizeof answer, "error: cannot run");
    size_t n = 0;
    char sink[4096];
    while (n < TAMXD_RUN_MAX) {
        size_t r = fread(answer + n, 1, TAMXD_RUN_MAX - n, f);
        if (r == 0)
            break;
        n += r;
    }
    while (fread(sink, 1, sizeof sink, f) > 0)
        ;
    pclose(f);
    return n;
}

/* Answers sum <offset> <len> with the decimal sum of the shared memory's bytes in that range. */
static size_t do_sum(const char *args)
{
    unsigned long long v[2];
    if (parse_numbers(args, v, 2) != 2)
        return (size_t)snprintf(answer, sizeof answer, "error: usage: sum <offset> <len>");
    if (shm_open_bar() != 0)
        return (size_t)snprintf(answer, sizeof answer, "error: no shared memory");
    if (v[0] > shm_size || v[1] > shm_size - v[0])
        return (size_t)snprintf(answer, sizeof answer, "error: out of range");
    unsigned long long sum = 0;
    for (unsigned long long k = 0; k < v[1]; k++)
        sum += shm[v[0] + k];
    return (size_t)snprintf(answer, sizeof answer, "%llu", sum);
}

/* Answers fill <offset> <len> <byte> after writing the byte over that range of the shared memory. */
static size_t do_fill(const char *args)
{
    unsigned long long v[3];
    if (parse_numbers(args, v, 3) != 3 || v[2] > 255)
        return (size_t)snprintf(answer, sizeof answer, "error: usage: fill <offset> <len> <byte>");
    if (shm_open_bar() != 0)
        return (size_t)snprintf(answer, sizeof answer, "error: no shared memory");
    if (v[0] > shm_size || v[1] > shm_size - v[0])
        return (size_t)snprintf(answer, sizeof answer, "error: out of range");
    for (unsigned long long k = 0; k < v[1]; k++)
        shm[v[0] + k] = (unsigned char)v[2];
    __sync_synchronize();
    return (size_t)snprintf(answer, sizeof answer, "ok");
}

/* Sends the end frame of a stream, a frame of length 0. */
static int send_end(int fd)
{
    return send_answer(fd, "", 0);
}

/* Sends a frame "error: <text>" and the end frame. */
static void send_error_end(int fd, const char *text)
{
    char buf[256];
    int n = snprintf(buf, sizeof buf, "error: %s", text);
    if (send_answer(fd, buf, (size_t)n) == 0)
        send_end(fd);
}

/* True when TamXOs closed the connection or sent anything during a stream, either of which ends the stream. */
static int peer_gone(int fd)
{
    struct pollfd p = { fd, POLLIN, 0 };
    return poll(&p, 1, 0) > 0;
}

/* Answers stream <n> <ms>: n frames "line <i>" ms milliseconds apart, then the end frame. */
static void do_stream(int fd, const char *args)
{
    unsigned long long v[2];
    if (parse_numbers(args, v, 2) != 2 || v[0] > 1000000 || v[1] > 60000) {
        send_error_end(fd, "usage: stream <n> <ms>");
        return;
    }
    for (unsigned long long i = 1; i <= v[0]; i++) {
        if (i > 1) {
            struct timespec t = { (time_t)(v[1] / 1000), (long)(v[1] % 1000) * 1000000L };
            while (nanosleep(&t, &t) != 0 && errno == EINTR)
                ;
            if (peer_gone(fd))
                return;
        }
        int n = snprintf(answer, sizeof answer, "line %llu", i);
        if (send_answer(fd, answer, (size_t)n) != 0)
            return;
    }
    send_end(fd);
}

/* The connection of http to the server in the guest: its socket, TamXOs' socket, the bytes read and not yet used, whether a byte came, why it failed (NULL when TamXOs went away). */
struct upstream {
    int fd;
    int peer;
    unsigned char buf[16384];
    size_t pos, len;
    int any;
    const char *why;
};

/* Reads more bytes from the server within its time limit; 1 when bytes came, 0 at its end, -1 on a failure. */
static int up_fill(struct upstream *u)
{
    struct pollfd p[2] = { { u->fd, POLLIN, 0 }, { u->peer, POLLIN, 0 } };
    int r;
    do
        r = poll(p, 2, u->any ? TAMXD_NEXT_MS : TAMXD_FIRST_MS);
    while (r < 0 && errno == EINTR);
    if (r < 0) {
        u->why = "poll failed";
        return -1;
    }
    if (r == 0) {
        u->why = u->any ? "timeout between bytes" : "timeout before the first byte";
        return -1;
    }
    if (p[1].revents != 0) {
        u->why = NULL;
        return -1;
    }
    ssize_t n;
    do
        n = read(u->fd, u->buf, sizeof u->buf);
    while (n < 0 && errno == EINTR);
    if (n < 0) {
        u->why = "read failed";
        return -1;
    }
    if (n == 0)
        return 0;
    u->pos = 0;
    u->len = (size_t)n;
    u->any = 1;
    return 1;
}

/* The next byte from the server, -2 at its end, -1 on a failure. */
static int up_byte(struct upstream *u)
{
    if (u->pos == u->len) {
        int r = up_fill(u);
        if (r <= 0)
            return r == 0 ? -2 : -1;
    }
    return u->buf[u->pos++];
}

/* Reads one line of up to cap - 1 bytes without its CR LF into s; its length, -2 at the end before any byte, -1 on a failure or an overlong line. */
static int up_line(struct upstream *u, char *s, size_t cap)
{
    size_t n = 0;
    for (;;) {
        int c = up_byte(u);
        if (c == -1)
            return -1;
        if (c == -2) {
            if (n == 0)
                return -2;
            break;
        }
        if (c == '\n')
            break;
        if (n + 1 >= cap) {
            u->why = "header line too long";
            return -1;
        }
        s[n++] = (char)c;
    }
    if (n > 0 && s[n - 1] == '\r')
        n--;
    s[n] = 0;
    return (int)n;
}

/* The length of the body's line gathered in answer. */
static size_t body_len;

/* Sends the gathered line without its CR as a frame, an empty one not at all since a frame of length 0 ends the stream; -1 when TamXOs cannot take it. */
static int body_flush(int fd)
{
    size_t n = body_len;
    if (n > 0 && answer[n - 1] == '\r')
        n--;
    body_len = 0;
    if (n == 0)
        return 0;
    return send_answer(fd, answer, n);
}

/* Adds body bytes, sending every whole line, and every TAMXD_ANSWER_MAX bytes of a longer one, as a frame. */
static int body_put(int fd, const unsigned char *p, size_t n)
{
    for (size_t k = 0; k < n; k++) {
        if (p[k] == '\n') {
            if (body_flush(fd) != 0)
                return -1;
            continue;
        }
        if (body_len == sizeof answer && body_flush(fd) != 0)
            return -1;
        answer[body_len++] = (char)p[k];
    }
    return 0;
}

/* Passes n body bytes (all until the server's end for n < 0) to TamXOs; 0 when done, 1 when the server ended first, -1 on a failure. */
static int body_copy(int fd, struct upstream *u, long long n)
{
    while (n != 0) {
        if (u->pos == u->len) {
            int r = up_fill(u);
            if (r < 0)
                return -1;
            if (r == 0)
                return n < 0 ? 0 : 1;
        }
        size_t m = u->len - u->pos;
        if (n > 0 && (unsigned long long)m > (unsigned long long)n)
            m = (size_t)n;
        if (body_put(fd, u->buf + u->pos, m) != 0) {
            u->why = NULL;
            return -1;
        }
        u->pos += m;
        if (n > 0)
            n -= (long long)m;
    }
    return 0;
}

/* True when the header line names the field (without case) and, for a word not NULL, its value contains the word (without case). */
static int header_has(const char *line, const char *field, const char *word)
{
    size_t f = strlen(field);
    if (strncasecmp(line, field, f) != 0 || line[f] != ':')
        return 0;
    if (word == NULL)
        return 1;
    size_t w = strlen(word);
    for (const char *p = line + f + 1; *p; p++)
        if (strncasecmp(p, word, w) == 0)
            return 1;
    return 0;
}

/* Decodes a chunked body into frames; 0 when done, -1 on a failure. */
static int body_chunked(int fd, struct upstream *u, char *line, size_t cap)
{
    for (;;) {
        int r = up_line(u, line, cap);
        if (r == -2)
            u->why = "response ends inside a chunk";
        if (r < 0)
            return -1;
        char *end;
        long long size = strtoll(line, &end, 16);
        if (end == line || size < 0) {
            u->why = "bad chunk size";
            return -1;
        }
        if (size == 0) {
            while (up_line(u, line, cap) > 0)
                ;
            return 0;
        }
        r = body_copy(fd, u, size);
        if (r == 1)
            u->why = "response ends inside a chunk";
        if (r != 0)
            return -1;
        r = up_line(u, line, cap);
        if (r == -1)
            return -1;
        if (r != 0) {
            u->why = "bad chunk end";
            return -1;
        }
    }
}

/* Answers http <METHOD> <port> <path> with the body after the request's first newline, or after the path when there is none: the status code, every line of the response's body, the end frame. */
static void do_http(int fd, const char *args, const char *body, size_t body_n)
{
    char method[16], path[1024];
    unsigned port;
    int used = 0;
    if (sscanf(args, "%15[A-Z] %u %1023s%n", method, &port, path, &used) != 3 || port == 0 || port > 65535 || path[0] != '/' || (args[used] != 0 && args[used] != ' ')) {
        send_error_end(fd, "usage: http <METHOD> <port> <path>");
        return;
    }
    /* A request without a newline, as the shell's vm stream sends it, carries its body after the path on the same line. */
    if (args[used] == ' ' && body_n == 0) {
        body = args + used + 1;
        body_n = strlen(body);
    }
    static struct upstream up;
    static char line[TAMXD_HEAD_MAX];
    struct upstream *u = &up;
    memset(u, 0, sizeof *u);
    u->peer = fd;
    u->fd = socket(AF_INET, SOCK_STREAM, 0);
    struct sockaddr_in a;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons((uint16_t)port);
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (u->fd < 0 || connect(u->fd, (struct sockaddr *)&a, sizeof a) != 0) {
        send_error_end(fd, "cannot connect");
        goto out;
    }
    char head[1400];
    int hn = snprintf(head, sizeof head, "%s %s HTTP/1.1\r\nHost: 127.0.0.1:%u\r\nContent-Type: application/json\r\nContent-Length: %zu\r\nAccept: */*\r\nConnection: close\r\n\r\n", method, path, port, body_n);
    if (write_all(u->fd, head, (size_t)hn) != 0 || write_all(u->fd, body, body_n) != 0) {
        send_error_end(fd, "cannot send the request");
        goto out;
    }
    int status = 0;
    int r = up_line(u, line, TAMXD_HEAD_MAX);
    if (r < 0 || sscanf(line, "HTTP/%*u.%*u %d", &status) != 1) {
        if (r != -1 || u->why != NULL)
            send_error_end(fd, r == -1 ? u->why : "no HTTP status line");
        goto out;
    }
    int chunked = 0;
    long long length = -1;
    size_t total = 0;
    for (;;) {
        r = up_line(u, line, TAMXD_HEAD_MAX);
        if (r < 0) {
            if (r != -1 || u->why != NULL)
                send_error_end(fd, r == -1 ? u->why : "response ends in its header");
            goto out;
        }
        if (r == 0)
            break;
        total += (size_t)r;
        if (total > TAMXD_HEAD_MAX) {
            send_error_end(fd, "header too long");
            goto out;
        }
        if (header_has(line, "Transfer-Encoding", "chunked"))
            chunked = 1;
        else if (header_has(line, "Content-Length", NULL))
            length = strtoll(strchr(line, ':') + 1, NULL, 10);
    }
    int n = snprintf(answer, sizeof answer, "%d", status);
    if (send_answer(fd, answer, (size_t)n) != 0)
        goto out;
    body_len = 0;
    if (chunked) {
        r = body_chunked(fd, u, line, TAMXD_HEAD_MAX);
    } else {
        r = body_copy(fd, u, length);
        if (r == 1) {
            u->why = "response shorter than its length";
            r = -1;
        }
    }
    if (r != 0 && u->why == NULL)
        goto out;
    if (body_flush(fd) != 0)
        goto out;
    if (r != 0)
        send_error_end(fd, u->why);
    else
        send_end(fd);
out:
    if (u->fd >= 0)
        close(u->fd);
}

/* The ring of M64b in the shared memory: its magic "TXVR", its version, the BGRA format, the offset of slot 0, the most slots and the header's field offsets. */
#define RING_MAGIC 0x52565854u
#define RING_VERSION 2
#define RING_FORMAT_BGRA 1
#define RING_SLOT0 4096
#define RING_SLOTS_MAX 64
#define RING_WIDTH 8
#define RING_HEIGHT 12
#define RING_STRIDE 16
#define RING_FORMAT 20
#define RING_FPS_NUM 24
#define RING_FPS_DEN 28
#define RING_SLOTS 32
#define RING_SLOT_BYTES 36
#define RING_SLOT0_AT 40
#define RING_HEAD 48
#define RING_TAIL 56
#define RING_TOTAL 64
#define RING_STATE 72
#define RING_MESSAGE 80
#define RING_MESSAGE_MAX 128
/* The sound fields of version 2: the region's offset and size, the bytes written and taken, the rate, the channels, the format and the sound's state. */
#define RING_AUDIO_AT 256
#define RING_AUDIO_SIZE 264
#define RING_AUDIO_HEAD 272
#define RING_AUDIO_TAIL 280
#define RING_AUDIO_RATE 288
#define RING_AUDIO_CHANNELS 292
#define RING_AUDIO_FORMAT 296
#define RING_AUDIO_STATE 300
/* The sound's rate, channels and format (s16le interleaved), and its states: none, running, ended with all sound in audio_head. */
#define AUDIO_RATE 48000
#define AUDIO_CHANNELS 2
#define AUDIO_FORMAT_S16LE 1
#define AUDIO_NONE 0
#define AUDIO_RUNNING 1
#define AUDIO_ENDED 2
/* The sound region's size, and the smaller one when the larger leaves fewer than two video slots. */
#define AUDIO_REGION (1u << 20)
#define AUDIO_REGION_SMALL (256u << 10)
/* The sound outputs a request may ask for. */
#define SOUND_RING 1
#define SOUND_ALSA 2
/* The ring's states: not started, running, ended with every frame in head, failed. */
#define RING_IDLE 0
#define RING_RUNNING 1
#define RING_ENDED 2
#define RING_ERROR 3
/* The smallest and largest frame side TamXOs may ask for. */
#define VIDEO_SIDE_MIN 16
#define VIDEO_SIDE_MAX 4096
/* The longest silence between two text frames of a video stream. */
#define VIDEO_ALIVE_MS 5000
/* Where ffmpeg and ffprobe lie on the gpu guest's disk with the libraries they need, and the files their error output goes to. */
#define VIDEO_DISK_BIN "/mnt/disk/ffmpeg/bin/"
#define VIDEO_DISK_LIBS "/mnt/disk/lib:/mnt/disk/ffmpeg/lib"
#define VIDEO_FFMPEG_LOG "/tmp/tamxd-ffmpeg.log"
#define VIDEO_FFPROBE_LOG "/tmp/tamxd-ffprobe.log"
/* The desktop's header in its region of the share (M69), written by TamXOs: magic J X D S, version, width, height, stride, format, where the pixels start, the generation TamXOs counts up after each change, the generation the viewer has shown, the rectangle of the last change, the state. */
#define DESK_MAGIC 0x53445854
#define DESK_WIDTH 8
#define DESK_HEIGHT 12
#define DESK_STRIDE 16
#define DESK_FORMAT 20
#define DESK_PIXELS 24
#define DESK_GEN 32
#define DESK_SEEN 40
#define DESK_RECT_X 48
#define DESK_RECT_Y 52
#define DESK_RECT_W 56
#define DESK_RECT_H 60
#define DESK_HEADER 4096

/* The bytes of a frame on their way into a slot. */
static unsigned char video_chunk[262144];

/* The offset of the current ring's header in the share (M71): a video's region starts there; slot 0 and the sound region are absolute offsets after it. */
static size_t ring_base;

/* The regions of the share that video children hold (M71): the child's pid (-1 while it is being forked), the offset and the size; the parent frees one when its child ended. */
#define VIDEO_REGIONS 8
static struct { pid_t pid; uint64_t off, size; } regions[VIDEO_REGIONS];

/* Stores a 32-bit field of the ring's header. */
static void ring_put32(size_t off, uint32_t v)
{
    *(volatile uint32_t *)(shm + ring_base + off) = v;
}

/* Stores a 64-bit field of the ring's header. */
static void ring_put64(size_t off, uint64_t v)
{
    *(volatile uint64_t *)(shm + ring_base + off) = v;
}

/* Publishes the state after an sfence, which makes the earlier writes through the write-combining mapping visible, with a release store. */
static void ring_state(uint32_t state)
{
    __builtin_ia32_sfence();
    __atomic_store_n((uint32_t *)(uintptr_t)(shm + ring_base + RING_STATE), state, __ATOMIC_RELEASE);
}

/* Writes the message field, cut at 127 bytes and NUL padded. */
static void ring_message(const char *text)
{
    size_t n = strlen(text);
    if (n > RING_MESSAGE_MAX - 1)
        n = RING_MESSAGE_MAX - 1;
    for (size_t k = 0; k < RING_MESSAGE_MAX; k++)
        shm[ring_base + RING_MESSAGE + k] = k < n ? (unsigned char)text[k] : 0;
}

/* Marks the ring failed with the text and sends it as "error: <text>" with the end frame. */
static void video_fail(int fd, const char *text)
{
    ring_message(text);
    ring_state(RING_ERROR);
    send_error_end(fd, text);
}

/* Marks the ring failed after TamXOs went away, which leaves nobody to tell. */
static void video_stopped(void)
{
    ring_message("stopped");
    ring_state(RING_ERROR);
}

/* One video request: the frame's size and layout in the ring, the frame rate, the frames the source holds (0 when not known), the frames produced, when the last text frame went out, the sound region (offset 0 for none) with its bytes written, and the sound outputs asked for; M71: the share's region the ring lies in (offset and size) and the position to start at in milliseconds. */
struct video {
    uint32_t w, h, stride;
    uint32_t fps_num, fps_den;
    uint64_t total;
    uint32_t slots, slot_bytes;
    uint64_t head;
    long long said_ms;
    uint64_t audio_at, audio_size, audio_head;
    int sound;
    uint64_t region_off, region;
    uint64_t from_ms;
};

/* Works out the slots from the region's size, after a sound region of 1 MiB or else 256 KiB when ring sound is wanted and either leaves two slots; NULL when two or more fit, else the error text in buf. */
static const char *video_layout(struct video *v, int ring_sound, char *buf, size_t cap)
{
    uint64_t frame = (uint64_t)v->stride * v->h;
    uint64_t slot = (frame + 4095) & ~(uint64_t)4095;
    static const uint64_t regions[3] = { AUDIO_REGION, AUDIO_REGION_SMALL, 0 };
    for (int k = ring_sound ? 0 : 2; k < 3; k++) {
        uint64_t a = regions[k];
        if (v->region < RING_SLOT0 + a)
            continue;
        uint64_t room = (v->region - RING_SLOT0 - a) / slot;
        if (room < 2)
            continue;
        v->slot_bytes = (uint32_t)slot;
        v->slots = room > RING_SLOTS_MAX ? RING_SLOTS_MAX : (uint32_t)room;
        v->audio_size = a;
        v->audio_at = a != 0 ? ring_base + RING_SLOT0 + (uint64_t)v->slots * slot : 0;
        return NULL;
    }
    uint64_t need = (RING_SLOT0 + 2 * slot + (1u << 20) - 1) >> 20;
    snprintf(buf, cap, "share too small, %llu MiB needed", (unsigned long long)need);
    return buf;
}

/* Publishes the sound's state after an sfence with a release store. */
static void audio_state(uint32_t state)
{
    __builtin_ia32_sfence();
    __atomic_store_n((uint32_t *)(uintptr_t)(shm + ring_base + RING_AUDIO_STATE), state, __ATOMIC_RELEASE);
}

/* Writes the header of an empty ring: state 0, the fields with head and tail 0, then state 1. */
static void video_header(const struct video *v, const char *message)
{
    ring_state(RING_IDLE);
    for (size_t k = 0; k < RING_SLOT0; k += 8)
        if (k != RING_STATE)
            ring_put64(k, 0);
    ring_put32(0, RING_MAGIC);
    ring_put32(4, RING_VERSION);
    ring_put32(RING_WIDTH, v->w);
    ring_put32(RING_HEIGHT, v->h);
    ring_put32(RING_STRIDE, v->stride);
    ring_put32(RING_FORMAT, RING_FORMAT_BGRA);
    ring_put32(RING_FPS_NUM, v->fps_num);
    ring_put32(RING_FPS_DEN, v->fps_den);
    ring_put32(RING_SLOTS, v->slots);
    ring_put32(RING_SLOT_BYTES, v->slot_bytes);
    ring_put64(RING_SLOT0_AT, ring_base + RING_SLOT0);
    ring_put64(RING_TOTAL, v->total);
    ring_put32(RING_STATE + 4, 0);
    if (v->audio_at != 0) {
        ring_put64(RING_AUDIO_AT, v->audio_at);
        ring_put64(RING_AUDIO_SIZE, v->audio_size);
        ring_put32(RING_AUDIO_RATE, AUDIO_RATE);
        ring_put32(RING_AUDIO_CHANNELS, AUDIO_CHANNELS);
        ring_put32(RING_AUDIO_FORMAT, AUDIO_FORMAT_S16LE);
        ring_put32(RING_AUDIO_STATE, AUDIO_RUNNING);
    }
    ring_message(message);
    ring_state(RING_RUNNING);
}

/* The milliseconds since an arbitrary start that never jump. */
static long long video_now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (long long)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}

/* Sends the keep-alive text frame "at <head>" when VIDEO_ALIVE_MS passed since the last text frame, since TamXOs ends a stream that stays silent for 30 s; -1 when TamXOs cannot take it. */
static int video_alive(int fd, struct video *v)
{
    long long now = video_now_ms();
    if (now - v->said_ms < VIDEO_ALIVE_MS)
        return 0;
    v->said_ms = now;
    int n = snprintf(answer, sizeof answer, "at %llu", (unsigned long long)v->head);
    return send_answer(fd, answer, (size_t)n);
}

/* Waits in 1 ms polls until the ring has a free slot, keeping the stream alive meanwhile; 0 then, -1 when TamXOs went away, -2 when its tail lies beyond head. */
static int video_room(struct video *v, int fd)
{
    for (;;) {
        uint64_t tail = __atomic_load_n((uint64_t *)(uintptr_t)(shm + ring_base + RING_TAIL), __ATOMIC_ACQUIRE);
        if (tail > v->head)
            return -2;
        if (v->head - tail < v->slots)
            return 0;
        if (peer_gone(fd) || video_alive(fd, v) != 0)
            return -1;
        usleep(1000);
    }
}

/* The address of the slot frame k goes into. */
static unsigned char *video_slot(const struct video *v, uint64_t k)
{
    return (unsigned char *)(uintptr_t)(shm + ring_base + RING_SLOT0 + (size_t)(k % v->slots) * v->slot_bytes);
}

/* Publishes the frame in slot head % slots: an sfence, then head + 1 with a release store. */
static void video_publish(struct video *v)
{
    v->head++;
    __builtin_ia32_sfence();
    __atomic_store_n((uint64_t *)(uintptr_t)(shm + ring_base + RING_HEAD), v->head, __ATOMIC_RELEASE);
}

/* Waits in 1 ms polls until the sound region has room, keeping the stream alive meanwhile; the free bytes, -1 when TamXOs went away, -2 when its sound tail lies beyond the sound's head. */
static long long audio_room(struct video *v, int fd)
{
    for (;;) {
        uint64_t tail = __atomic_load_n((uint64_t *)(uintptr_t)(shm + ring_base + RING_AUDIO_TAIL), __ATOMIC_ACQUIRE);
        if (tail > v->audio_head)
            return -2;
        uint64_t used = v->audio_head - tail;
        if (used < v->audio_size)
            return (long long)(v->audio_size - used);
        if (peer_gone(fd) || video_alive(fd, v) != 0)
            return -1;
        usleep(1000);
    }
}

/* Copies n sound bytes to the region at the sound's head, wrapping at its end, and publishes them: an sfence, then audio_head with a release store; the caller made sure of the room. */
static void audio_put(struct video *v, const unsigned char *p, size_t n)
{
    while (n > 0) {
        size_t pos = (size_t)(v->audio_head % v->audio_size);
        size_t m = v->audio_size - pos < n ? v->audio_size - pos : n;
        memcpy((unsigned char *)(uintptr_t)(shm + v->audio_at + pos), p, m);
        v->audio_head += m;
        p += m;
        n -= m;
    }
    __builtin_ia32_sfence();
    __atomic_store_n((uint64_t *)(uintptr_t)(shm + ring_base + RING_AUDIO_HEAD), v->audio_head, __ATOMIC_RELEASE);
}

/* The word for what a stream does with the sound. */
static const char *sound_word(int sound)
{
    static const char *const words[4] = { "none", "ring", "alsa", "both" };
    return words[sound & 3];
}

/* Sends the first text frame "video <w>x<h> <fps_num>/<fps_den> <total> <slots> <how> sound <s> region <offset> <size>" (the region since M71). */
static int video_announce(int fd, struct video *v, const char *how, int sound)
{
    v->said_ms = video_now_ms();
    int n = snprintf(answer, sizeof answer, "video %ux%u %u/%u %llu %u %s sound %s region %llu %llu", v->w, v->h, v->fps_num, v->fps_den, (unsigned long long)v->total, v->slots, how, sound_word(sound), (unsigned long long)v->region_off, (unsigned long long)v->region);
    return send_answer(fd, answer, (size_t)n);
}

/* Ends a ring whose frames and sound are all in head: total = head, the sound's state 2, state 2, the text frame "end <frames>" and the end frame. */
static void video_finish(int fd, const struct video *v)
{
    ring_put64(RING_TOTAL, v->head);
    if (v->audio_at != 0)
        audio_state(AUDIO_ENDED);
    ring_state(RING_ENDED);
    int n = snprintf(answer, sizeof answer, "end %llu", (unsigned long long)v->head);
    if (send_answer(fd, answer, (size_t)n) == 0)
        send_end(fd);
}

/* Draws test frame k into its slot row by row: a gradient, a white bar that moves 4 pixels a frame and the frame number's low 16 bits as 8x8 blocks along the top edge, bit 0 at the left, white for 1 and black for 0. */
static void video_test_frame(const struct video *v, uint64_t k)
{
    unsigned char *slot = video_slot(v, k);
    uint32_t bar = (uint32_t)((k * 4) % v->w);
    uint32_t bar_w = v->w / 16 > 2 ? v->w / 16 : 2;
    for (uint32_t y = 0; y < v->h; y++) {
        for (uint32_t x = 0; x < v->w; x++) {
            unsigned char *p = video_chunk + (size_t)x * 4;
            uint32_t bit = x / 8;
            unsigned char b = (unsigned char)(x * 255 / v->w), g = (unsigned char)(y * 255 / v->h), r = 64;
            if (x - bar < bar_w)
                b = g = r = 255;
            if (y < 8 && bit < 16)
                b = g = r = ((k >> bit) & 1) ? 255 : 0;
            p[0] = b;
            p[1] = g;
            p[2] = r;
            p[3] = 255;
        }
        memcpy(slot + (size_t)y * v->stride, video_chunk, v->stride);
    }
}

/* One period of the test tone in 1024 steps at a quarter of full scale, and the phase between calls. */
static int16_t tone_table[1024];
static uint32_t tone_phase;

/* The sine of x in -pi to pi from its Taylor series, since the static build links no libm. */
static double tone_sin(double x)
{
    double t = x, s = x;
    for (int k = 1; k < 12; k++) {
        t *= -x * x / ((2.0 * k) * (2.0 * k + 1));
        s += t;
    }
    return s;
}

/* Fills the tone's table and starts its phase at 0. */
static void tone_init(void)
{
    const double pi = 3.14159265358979323846;
    for (int i = 0; i < 1024; i++) {
        double x = 2 * pi * i / 1024;
        tone_table[i] = (int16_t)(8192 * tone_sin(x > pi ? x - 2 * pi : x));
    }
    tone_phase = 0;
}

/* Writes n stereo samples of the 440 Hz tone into the sound region, waiting for room; 0 when written, -1 when TamXOs went away, -2 when its sound tail lies beyond the sound's head. */
static int tone_write(int fd, struct video *v, uint64_t n)
{
    const uint32_t step = (uint32_t)((440ULL << 32) / AUDIO_RATE);
    while (n > 0) {
        long long room = audio_room(v, fd);
        if (room < 0)
            return (int)room;
        uint64_t m = (uint64_t)room / 4;
        if (m == 0) {
            usleep(1000);
            continue;
        }
        if (m > n)
            m = n;
        if (m > sizeof video_chunk / 4)
            m = sizeof video_chunk / 4;
        for (uint64_t k = 0; k < m; k++) {
            uint16_t s = (uint16_t)tone_table[tone_phase >> 22];
            tone_phase += step;
            video_chunk[k * 4] = (unsigned char)(s & 0xFF);
            video_chunk[k * 4 + 1] = (unsigned char)(s >> 8);
            video_chunk[k * 4 + 2] = (unsigned char)(s & 0xFF);
            video_chunk[k * 4 + 3] = (unsigned char)(s >> 8);
        }
        audio_put(v, video_chunk, (size_t)m * 4);
        n -= m;
    }
    return 0;
}

/* Plays test:<n>[:<fps>]: the synthetic frames from the one at from_ms up to n, announced at fps (30 when not given), as fast as the ring takes them, with a 440 Hz tone into the sound region when it exists. */
static void video_test(int fd, struct video *v, const char *spec)
{
    char *end;
    unsigned long long n = strtoull(spec, &end, 10);
    unsigned long long fps = 30;
    int bad = end == spec;
    if (!bad && *end == ':') {
        const char *f = end + 1;
        fps = strtoull(f, &end, 10);
        bad = end == f;
    }
    if (bad || *end != 0 || n > 100000000ULL || fps == 0 || fps > 1000) {
        video_fail(fd, "usage: video <w> <h> test:<n>[:<fps>]");
        return;
    }
    v->fps_num = (uint32_t)fps;
    v->fps_den = 1;
    uint64_t k0 = v->from_ms * fps / 1000;
    if (k0 > n)
        k0 = n;
    v->total = n - k0;
    video_header(v, "test");
    if (video_announce(fd, v, "test", v->audio_at != 0 ? SOUND_RING : 0) != 0)
        return;
    tone_init();
    uint64_t carry = 0;
    while (v->head < v->total) {
        int r = video_room(v, fd);
        if (r == -2) {
            video_fail(fd, "tail beyond head");
            return;
        }
        if (r != 0 || peer_gone(fd)) {
            video_stopped();
            return;
        }
        video_test_frame(v, v->head + k0);
        video_publish(v);
        if (v->audio_at != 0) {
            uint64_t due = (uint64_t)AUDIO_RATE * v->fps_den + carry;
            carry = due % v->fps_num;
            r = tone_write(fd, v, due / v->fps_num);
            if (r == -2) {
                video_fail(fd, "sound tail beyond head");
                return;
            }
            if (r != 0) {
                video_stopped();
                return;
            }
        }
        if (video_alive(fd, v) != 0) {
            video_stopped();
            return;
        }
    }
    video_finish(fd, v);
}

/* Finds ffmpeg or ffprobe on the guest's disk, else in PATH, into buf; 1 for the disk's copy, 0 for PATH's, -1 for none. */
static int video_tool(const char *name, char *buf, size_t cap)
{
    snprintf(buf, cap, "%s%s", VIDEO_DISK_BIN, name);
    if (access(buf, X_OK) == 0)
        return 1;
    const char *path = getenv("PATH");
    while (path != NULL && *path != 0) {
        const char *colon = strchr(path, ':');
        size_t n = colon != NULL ? (size_t)(colon - path) : strlen(path);
        if (n > 0 && n + strlen(name) + 2 < cap) {
            snprintf(buf, cap, "%.*s/%s", (int)n, path, name);
            if (access(buf, X_OK) == 0)
                return 0;
        }
        path = colon != NULL ? colon + 1 : NULL;
    }
    return -1;
}

/* Starts prog with argv, its output into a pipe whose read end goes to *out, for sound not NULL its fd 3 into a second pipe whose read end goes to *sound, and its error output into the file err; the child's pid, -1 on a failure. */
static pid_t video_spawn(const char *prog, char *const argv[], int disk, int *out, int *sound, const char *err)
{
    int p[2], a[2] = { -1, -1 };
    if (pipe(p) != 0)
        return -1;
    if (sound != NULL && pipe(a) != 0) {
        close(p[0]);
        close(p[1]);
        return -1;
    }
    pid_t pid = fork();
    if (pid < 0) {
        close(p[0]);
        close(p[1]);
        if (sound != NULL) {
            close(a[0]);
            close(a[1]);
        }
        return -1;
    }
    if (pid == 0) {
        signal(SIGPIPE, SIG_DFL);
        int in = open("/dev/null", O_RDONLY);
        int e = open(err, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        dup2(in, 0);
        dup2(p[1], 1);
        if (e >= 0)
            dup2(e, 2);
        if (sound != NULL && a[1] != 3)
            dup2(a[1], 3);
        for (int k = sound != NULL ? 4 : 3; k < 256; k++)
            close(k);
        if (disk)
            setenv("LD_LIBRARY_PATH", VIDEO_DISK_LIBS, 1);
        execv(prog, argv);
        _exit(127);
    }
    close(p[1]);
    *out = p[0];
    if (sound != NULL) {
        close(a[1]);
        *sound = a[0];
    }
    return pid;
}

/* Runs prog with argv, every standard stream on /dev/null, and waits for it; best effort, its result is not looked at. */
static void run_quiet(const char *prog, char *const argv[])
{
    pid_t pid = fork();
    if (pid < 0)
        return;
    if (pid == 0) {
        int n = open("/dev/null", O_RDWR);
        dup2(n, 0);
        dup2(n, 1);
        dup2(n, 2);
        for (int k = 3; k < 256; k++)
            close(k);
        execv(prog, argv);
        _exit(127);
    }
    int status;
    while (waitpid(pid, &status, 0) < 0 && errno == EINTR)
        ;
}

/* True when s contains the word without regard to case. */
static int has_nocase(const char *s, const char *word)
{
    size_t w = strlen(word);
    for (; *s; s++)
        if (strncasecmp(s, word, w) == 0)
            return 1;
    return 0;
}

/* The lowest playback device of the card from /proc/asound/card<N>/pcm<D>p, -1 for none. */
static int alsa_first_playback(int card)
{
    char path[64];
    snprintf(path, sizeof path, "/proc/asound/card%d", card);
    DIR *d = opendir(path);
    if (d == NULL)
        return -1;
    int best = -1;
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        char *end;
        if (strncmp(e->d_name, "pcm", 3) != 0 || e->d_name[3] < '0' || e->d_name[3] > '9')
            continue;
        long dev = strtol(e->d_name + 3, &end, 10);
        if (strcmp(end, "p") == 0 && (best < 0 || dev < best))
            best = (int)dev;
    }
    closedir(d);
    return best;
}

/* Picks the ALSA device for the sound into dev: TAMXD_ALSA, else device 0 of the first card that names neither NVidia nor HDMI, else the first playback device of an HDMI card; the card's number into *card (-1 when not known), 0 when there is no device. */
static int alsa_device(char *dev, size_t cap, int *card)
{
    const char *env = getenv("TAMXD_ALSA");
    if (env != NULL && env[0] != 0) {
        snprintf(dev, cap, "%s", env);
        const char *c = strchr(env, ':');
        *card = c != NULL && c[1] >= '0' && c[1] <= '9' ? atoi(c + 1) : -1;
        return 1;
    }
    static char text[4096];
    int fd = open("/proc/asound/cards", O_RDONLY);
    if (fd < 0)
        return 0;
    ssize_t n = read(fd, text, sizeof text - 1);
    close(fd);
    if (n <= 0)
        return 0;
    text[n] = 0;
    int cards[8], hdmi[8], count = 0;
    for (char *line = text; line != NULL && *line != 0 && count < 8;) {
        char *nl = strchr(line, '\n');
        if (nl != NULL)
            *nl = 0;
        char *s = line;
        while (*s == ' ')
            s++;
        if (*s >= '0' && *s <= '9' && strchr(s, '[') != NULL) {
            cards[count] = atoi(s);
            hdmi[count] = has_nocase(s, "nvidia") || has_nocase(s, "hdmi");
            count++;
        }
        line = nl != NULL ? nl + 1 : NULL;
    }
    for (int k = 0; k < count; k++) {
        char path[64];
        snprintf(path, sizeof path, "/proc/asound/card%d/pcm0p", cards[k]);
        if (!hdmi[k] && access(path, F_OK) == 0) {
            snprintf(dev, cap, "plughw:%d,0", cards[k]);
            *card = cards[k];
            return 1;
        }
    }
    for (int k = 0; k < count; k++) {
        int d = hdmi[k] ? alsa_first_playback(cards[k]) : -1;
        if (d >= 0) {
            snprintf(dev, cap, "plughw:%d,%d", cards[k], d);
            *card = cards[k];
            return 1;
        }
    }
    return 0;
}

/* Turns the card's usual playback controls up and on and its auto-mute off through amixer, each best effort. */
static void alsa_unmute(int card)
{
    char prog[512], num[16];
    if (card < 0 || video_tool("amixer", prog, sizeof prog) < 0)
        return;
    snprintf(num, sizeof num, "%d", card);
    static const char *const controls[5] = { "Master", "PCM", "Speaker", "Headphone", "Front" };
    for (int k = 0; k < 5; k++) {
        char *argv[] = { "amixer", "-q", "-c", num, "sset", (char *)controls[k], "90%", "unmute", NULL };
        run_quiet(prog, argv);
    }
    char *argv[] = { "amixer", "-q", "-c", num, "sset", "Auto-Mute Mode", "Disabled", NULL };
    run_quiet(prog, argv);
}

/* Waits for the child and tells whether it exited with 0. */
static int video_reap(pid_t pid)
{
    int status;
    while (waitpid(pid, &status, 0) < 0)
        if (errno != EINTR)
            return 0;
    return WIFEXITED(status) && WEXITSTATUS(status) == 0;
}

/* Puts the last line of the error file, or the fallback when it has none, into buf. */
static void video_last_line(const char *path, const char *fallback, char *buf, size_t cap)
{
    static char text[4096];
    snprintf(buf, cap, "%s", fallback);
    int fd = open(path, O_RDONLY);
    if (fd < 0)
        return;
    off_t size = lseek(fd, 0, SEEK_END);
    off_t from = size > (off_t)sizeof text - 1 ? size - (off_t)sizeof text + 1 : 0;
    ssize_t n = pread(fd, text, sizeof text - 1, from);
    close(fd);
    while (n > 0 && (text[n - 1] == '\n' || text[n - 1] == '\r' || text[n - 1] == ' '))
        n--;
    if (n <= 0)
        return;
    text[n] = 0;
    char *line = strrchr(text, '\n');
    line = line != NULL ? line + 1 : text;
    snprintf(buf, cap, "%.120s", line);
}

/* Copies the value of the line "key=value" in ffprobe's output into buf; NULL when there is none. */
static const char *video_probe_value(const char *text, const char *key, char *buf, size_t cap)
{
    size_t k = strlen(key);
    for (const char *line = text; line != NULL && *line != 0;) {
        const char *nl = strchr(line, '\n');
        size_t n = nl != NULL ? (size_t)(nl - line) : strlen(line);
        if (n > k && strncmp(line, key, k) == 0 && line[k] == '=') {
            size_t m = n - k - 1;
            if (m > 0 && line[k + m] == '\r')
                m--;
            snprintf(buf, cap, "%.*s", (int)m, line + k + 1);
            return buf;
        }
        line = nl != NULL ? nl + 1 : NULL;
    }
    return NULL;
}

/* Asks ffprobe for the source's first video stream: frame rate and frame count into v, "<how> <codec> <W>x<H>" into desc; NULL on success, else the error text, kept in err when it came from ffprobe. */
static const char *video_probe(struct video *v, const char *src, const char *how, char *desc, size_t dcap, char *err, size_t ecap)
{
    char prog[512];
    int disk = video_tool("ffprobe", prog, sizeof prog);
    if (disk < 0)
        return "no ffprobe";
    char *argv[] = { "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name,width,height,r_frame_rate,nb_frames", "-of", "default=noprint_wrappers=1", (char *)src, NULL };
    int out;
    pid_t pid = video_spawn(prog, argv, disk, &out, NULL, VIDEO_FFPROBE_LOG);
    if (pid < 0)
        return "cannot start ffprobe";
    size_t n = 0;
    for (;;) {
        ssize_t r = read(out, answer + n, sizeof answer - 1 - n);
        if (r < 0 && errno == EINTR)
            continue;
        if (r <= 0)
            break;
        n += (size_t)r;
        if (n == sizeof answer - 1)
            break;
    }
    answer[n] = 0;
    close(out);
    if (!video_reap(pid)) {
        video_last_line(VIDEO_FFPROBE_LOG, "ffprobe failed", err, ecap);
        return err;
    }
    char rate[64], frames[64], codec[32], width[16], height[16];
    if (video_probe_value(answer, "r_frame_rate", rate, sizeof rate) == NULL)
        return "no video stream";
    unsigned long num = 0, den = 0;
    if (sscanf(rate, "%lu/%lu", &num, &den) != 2 || num == 0 || den == 0 || num > 0xFFFFFFFFUL || den > 0xFFFFFFFFUL || num / den > 1000) {
        num = 30;
        den = 1;
    }
    v->fps_num = (uint32_t)num;
    v->fps_den = (uint32_t)den;
    v->total = 0;
    if (video_probe_value(answer, "nb_frames", frames, sizeof frames) != NULL && frames[0] >= '0' && frames[0] <= '9')
        v->total = strtoull(frames, NULL, 10);
    if (video_probe_value(answer, "codec_name", codec, sizeof codec) == NULL)
        snprintf(codec, sizeof codec, "?");
    if (video_probe_value(answer, "width", width, sizeof width) == NULL)
        snprintf(width, sizeof width, "?");
    if (video_probe_value(answer, "height", height, sizeof height) == NULL)
        snprintf(height, sizeof height, "?");
    snprintf(desc, dcap, "%s %s %sx%s", how, codec, width, height);
    return NULL;
}

/* Asks ffprobe whether the source has an audio stream; 1 when it has, 0 when not or when ffprobe cannot tell. */
static int video_probe_audio(const char *src)
{
    char prog[512];
    int disk = video_tool("ffprobe", prog, sizeof prog);
    if (disk < 0)
        return 0;
    char *argv[] = { "ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_type", "-of", "csv=p=0", (char *)src, NULL };
    int out;
    pid_t pid = video_spawn(prog, argv, disk, &out, NULL, VIDEO_FFPROBE_LOG);
    if (pid < 0)
        return 0;
    char buf[256];
    size_t n = 0;
    for (;;) {
        ssize_t r = read(out, buf + n, sizeof buf - 1 - n);
        if (r < 0 && errno == EINTR)
            continue;
        if (r <= 0)
            break;
        n += (size_t)r;
        if (n == sizeof buf - 1)
            break;
    }
    buf[n] = 0;
    close(out);
    int ok = video_reap(pid);
    return ok && strncmp(buf, "audio", 5) == 0;
}

/* Moves ffmpeg's video into the slots and its sound into the sound region as each has room, polling both pipes so that neither blocks ffmpeg on the other; 0 at ffmpeg's end, -1 for a cut frame or an error, -2 for a video tail beyond head, -4 for a sound tail beyond head, -3 when TamXOs went away. */
static int video_pump(int fd, struct video *v, int vfd, int afd)
{
    size_t want = (size_t)v->stride * v->h;
    size_t got = 0;
    while (vfd >= 0 || afd >= 0) {
        uint64_t tail = __atomic_load_n((uint64_t *)(uintptr_t)(shm + ring_base + RING_TAIL), __ATOMIC_ACQUIRE);
        if (tail > v->head)
            return -2;
        int vroom = vfd >= 0 && v->head - tail < v->slots;
        uint64_t aroom = 0;
        if (afd >= 0) {
            uint64_t atail = __atomic_load_n((uint64_t *)(uintptr_t)(shm + ring_base + RING_AUDIO_TAIL), __ATOMIC_ACQUIRE);
            if (atail > v->audio_head)
                return -4;
            aroom = v->audio_size - (v->audio_head - atail);
        }
        struct pollfd p[3];
        int np = 0, iv = -1, ia = -1;
        p[np].fd = fd;
        p[np].events = POLLIN;
        p[np++].revents = 0;
        if (vroom) {
            iv = np;
            p[np].fd = vfd;
            p[np].events = POLLIN;
            p[np++].revents = 0;
        }
        if (aroom > 0) {
            ia = np;
            p[np].fd = afd;
            p[np].events = POLLIN;
            p[np++].revents = 0;
        }
        int waiting = (vfd >= 0 && !vroom) || (afd >= 0 && aroom == 0);
        int r = poll(p, (nfds_t)np, waiting ? 1 : 200);
        if (r < 0 && errno != EINTR)
            return -1;
        if (r > 0 && p[0].revents != 0)
            return -3;
        if (video_alive(fd, v) != 0)
            return -3;
        if (r <= 0)
            continue;
        if (iv >= 0 && p[iv].revents != 0) {
            size_t m = want - got > sizeof video_chunk ? sizeof video_chunk : want - got;
            ssize_t n = read(vfd, video_chunk, m);
            if (n < 0 && errno != EINTR && errno != EAGAIN)
                return -1;
            if (n == 0) {
                if (got != 0)
                    return -1;
                vfd = -1;
            }
            if (n > 0) {
                memcpy(video_slot(v, v->head) + got, video_chunk, (size_t)n);
                got += (size_t)n;
                if (got == want) {
                    video_publish(v);
                    got = 0;
                }
            }
        }
        if (ia >= 0 && p[ia].revents != 0) {
            size_t m = aroom > sizeof video_chunk ? sizeof video_chunk : (size_t)aroom;
            ssize_t n = read(afd, video_chunk, m);
            if (n < 0 && errno != EINTR && errno != EAGAIN)
                return -1;
            if (n == 0)
                afd = -1;
            if (n > 0)
                audio_put(v, video_chunk, (size_t)n);
        }
    }
    return 0;
}

/* Plays a file or URL through ffprobe and ffmpeg, decoding on the card with -hwaccel cuda when /dev/nvidiactl exists, its sound into the region and the ALSA device as asked and found. */
static void video_ffmpeg(int fd, struct video *v, const char *src)
{
    char prog[512], desc[RING_MESSAGE_MAX], err[160], scale[32], alsa[128];
    int disk = video_tool("ffmpeg", prog, sizeof prog);
    if (disk < 0) {
        video_fail(fd, "no ffmpeg");
        return;
    }
    const char *how = access("/dev/nvidiactl", F_OK) == 0 ? "cuda" : "software";
    /* A text frame before the probe keeps the stream alive while ffprobe takes its time (M71); the player skips it. */
    if (send_answer(fd, "wait", 4) != 0)
        return;
    v->said_ms = video_now_ms();
    const char *why = video_probe(v, src, how, desc, sizeof desc, err, sizeof err);
    if (why != NULL) {
        video_fail(fd, why);
        return;
    }
    if (v->from_ms != 0 && v->total != 0) {
        uint64_t skip = v->from_ms * v->fps_num / (1000ULL * v->fps_den);
        v->total = skip < v->total ? v->total - skip : 0;
    }
    int audio = v->sound != 0 && video_probe_audio(src);
    int sound = 0;
    if (audio && (v->sound & SOUND_RING) != 0) {
        char lerr[96];
        why = video_layout(v, 1, lerr, sizeof lerr);
        if (why != NULL) {
            video_fail(fd, why);
            return;
        }
        if (v->audio_at != 0)
            sound |= SOUND_RING;
    }
    int card = -1;
    if (audio && (v->sound & SOUND_ALSA) != 0 && alsa_device(alsa, sizeof alsa, &card)) {
        alsa_unmute(card);
        sound |= SOUND_ALSA;
    }
    /* Should the guest's one CPU be the limit, the card can scale as well: -hwaccel_output_format cuda -vf scale_cuda=<w>:<h>:format=bgr0,hwdownload,format=bgr0. */
    snprintf(scale, sizeof scale, "scale=%u:%u", v->w, v->h);
    char *argv[48];
    int a = 0;
    argv[a++] = "ffmpeg";
    argv[a++] = "-nostdin";
    argv[a++] = "-loglevel";
    argv[a++] = "error";
    if (strcmp(how, "cuda") == 0) {
        argv[a++] = "-hwaccel";
        argv[a++] = "cuda";
    }
    char from[32];
    if (v->from_ms != 0) {
        snprintf(from, sizeof from, "%llu.%03llu", (unsigned long long)(v->from_ms / 1000), (unsigned long long)(v->from_ms % 1000));
        argv[a++] = "-ss";
        argv[a++] = from;
    }
    argv[a++] = "-i";
    argv[a++] = (char *)src;
    argv[a++] = "-map";
    argv[a++] = "0:v:0";
    argv[a++] = "-sn";
    argv[a++] = "-fps_mode";
    argv[a++] = "cfr";
    argv[a++] = "-vf";
    argv[a++] = scale;
    argv[a++] = "-pix_fmt";
    argv[a++] = "bgra";
    argv[a++] = "-f";
    argv[a++] = "rawvideo";
    argv[a++] = "pipe:1";
    for (int k = 0; k < 2; k++) {
        int bit = k == 0 ? SOUND_RING : SOUND_ALSA;
        if ((sound & bit) == 0)
            continue;
        argv[a++] = "-map";
        argv[a++] = "0:a:0";
        argv[a++] = "-ac";
        argv[a++] = "2";
        argv[a++] = "-ar";
        argv[a++] = "48000";
        argv[a++] = "-f";
        argv[a++] = bit == SOUND_RING ? "s16le" : "alsa";
        argv[a++] = bit == SOUND_RING ? "pipe:3" : alsa;
    }
    argv[a] = NULL;
    int out, sound_fd = -1;
    pid_t pid = video_spawn(prog, argv, disk, &out, (sound & SOUND_RING) != 0 ? &sound_fd : NULL, VIDEO_FFMPEG_LOG);
    if (pid < 0) {
        video_fail(fd, "cannot start ffmpeg");
        return;
    }
    video_header(v, desc);
    /* 0 at ffmpeg's end, -1 for a cut frame or an error, -2 and -4 for a tail beyond head, -3 when TamXOs went away. */
    int r = video_announce(fd, v, how, sound) == 0 ? video_pump(fd, v, out, sound_fd) : -3;
    if (r != 0)
        kill(pid, SIGKILL);
    close(out);
    if (sound_fd >= 0)
        close(sound_fd);
    int ok = video_reap(pid);
    if (r == -3) {
        video_stopped();
        return;
    }
    if (r == -2 || r == -4) {
        video_fail(fd, r == -2 ? "tail beyond head" : "sound tail beyond head");
        return;
    }
    if (r != 0 || !ok) {
        video_last_line(VIDEO_FFMPEG_LOG, "ffmpeg failed", err, sizeof err);
        video_fail(fd, err);
        return;
    }
    if (v->head == 0) {
        video_fail(fd, "no frames");
        return;
    }
    video_finish(fd, v);
}

/* Parses video <w> <h> [sound <ring|alsa|both|none>] [from <seconds>] [region <bytes>] <source> into v and the source; 0, or -1 with the usage in err (M71: from and region). */
static int video_parse(const char *args, struct video *v, const char **src, char *err, size_t ecap)
{
    unsigned long long n[2];
    char *end;
    memset(v, 0, sizeof *v);
    n[0] = strtoull(args, &end, 10);
    int ok = end != args && *end == ' ';
    const char *s = end;
    if (ok) {
        while (*s == ' ')
            s++;
        n[1] = strtoull(s, &end, 10);
        ok = end != s && *end == ' ';
        s = end;
    }
    while (ok && *s == ' ')
        s++;
    while (ok) {
        if (strncmp(s, "sound ", 6) == 0) {
            s += 6;
            while (*s == ' ')
                s++;
            static const char *const modes[4] = { "none", "ring", "alsa", "both" };
            int found = -1;
            for (int k = 0; k < 4; k++) {
                size_t m = strlen(modes[k]);
                if (strncmp(s, modes[k], m) == 0 && s[m] == ' ')
                    found = k;
            }
            ok = found >= 0;
            if (ok) {
                v->sound = found;
                s += strlen(modes[found]);
            }
        } else if (strncmp(s, "from ", 5) == 0 || strncmp(s, "region ", 7) == 0) {
            int from = s[0] == 'f';
            s += from ? 5 : 7;
            while (*s == ' ')
                s++;
            unsigned long long x = strtoull(s, &end, 10);
            ok = end != s && *end == ' ' && x <= (from ? 100000000ULL : 1ULL << 40);
            if (from)
                v->from_ms = x * 1000;
            else
                v->region = x;
            s = end;
        } else {
            break;
        }
        while (ok && *s == ' ')
            s++;
    }
    if (!ok || *s == 0 || n[0] < VIDEO_SIDE_MIN || n[0] > VIDEO_SIDE_MAX || n[1] < VIDEO_SIDE_MIN || n[1] > VIDEO_SIDE_MAX) {
        snprintf(err, ecap, "usage: video <w> <h> [sound <ring|alsa|both|none>] [from <seconds>] [region <bytes>] <source>, 16 to 4096 pixels each");
        return -1;
    }
    v->w = (uint32_t)n[0];
    v->h = (uint32_t)n[1];
    v->stride = v->w * 4;
    *src = s;
    return 0;
}

/* Reaps the children that ended and frees their regions (M71). */
static void video_reap_children(void)
{
    int st;
    pid_t p;
    while ((p = waitpid(-1, &st, WNOHANG)) > 0)
        for (int k = 0; k < VIDEO_REGIONS; k++)
            if (regions[k].pid == p)
                regions[k].pid = 0;
}

/* Finds room in the share for a ring of wish bytes, else the largest free stretch of at least least bytes, first fit between the regions in use; the offset with the size in *size, or -1 (M71). */
static int64_t video_region_find(uint64_t wish, uint64_t least, uint64_t *size)
{
    uint64_t at = 0, best_off = 0, best = 0;
    for (;;) {
        uint64_t next = shm_size, next_end = shm_size;
        for (int k = 0; k < VIDEO_REGIONS; k++)
            if (regions[k].pid != 0 && regions[k].off + regions[k].size > at && regions[k].off < next) {
                next = regions[k].off < at ? at : regions[k].off;
                next_end = regions[k].off + regions[k].size;
            }
        uint64_t gap = next > at ? next - at : 0;
        if (gap >= wish) {
            *size = wish;
            return (int64_t)at;
        }
        if (gap > best) {
            best = gap;
            best_off = at;
        }
        if (next >= shm_size)
            break;
        at = next_end;
    }
    if (best >= least) {
        *size = best & ~(uint64_t)4095;
        return (int64_t)best_off;
    }
    return -1;
}

/* Takes a region of the share for a video, in the parent before the fork (M71): the share mapped, the wish from the request (the whole share without one) cut to the share and raised to the least, which is the header, two slots and the small sound region when ring sound is asked for; 0 with v's region set, or -1 with the text in err. */
static int video_region(struct video *v, char *err, size_t ecap)
{
    if (shm_open_bar() != 0) {
        snprintf(err, ecap, "no shared memory");
        return -1;
    }
    uint64_t slot = ((uint64_t)v->stride * v->h + 4095) & ~(uint64_t)4095;
    uint64_t least = RING_SLOT0 + 2 * slot + ((v->sound & SOUND_RING) != 0 ? AUDIO_REGION_SMALL : 0);
    if (shm_size < least) {
        snprintf(err, ecap, "share too small, %llu MiB needed", (unsigned long long)((least + (1u << 20) - 1) >> 20));
        return -1;
    }
    uint64_t wish = v->region != 0 ? (v->region + 4095) & ~(uint64_t)4095 : shm_size;
    if (wish < least)
        wish = least;
    if (wish > shm_size)
        wish = shm_size;
    uint64_t size = 0;
    int64_t off = video_region_find(wish, least, &size);
    if (off < 0) {
        snprintf(err, ecap, "no room in the share");
        return -1;
    }
    v->region_off = (uint64_t)off;
    v->region = size;
    return 0;
}

/* Runs a parsed video request in its region: the layout, then the test source or ffmpeg, the text frame "video …" first and "end <frames>" last, then the end frame. */
static void video_run(int fd, struct video *v, const char *src)
{
    ring_base = (size_t)v->region_off;
    int test = strncmp(src, "test:", 5) == 0;
    char err[96];
    const char *why = video_layout(v, test && (v->sound & SOUND_RING) != 0, err, sizeof err);
    if (why != NULL) {
        video_fail(fd, why);
        return;
    }
    if (test)
        video_test(fd, v, src + 5);
    else
        video_ffmpeg(fd, v, src);
}

/* Parses desktop <w> <h> [region <bytes>] (M69); 0, or -1 with the usage in err. */
static int desktop_parse(const char *args, unsigned *w, unsigned *h, uint64_t *wish, char *err, size_t ecap)
{
    char *end;
    unsigned long long a = strtoull(args, &end, 10);
    int ok = end != args && *end == ' ';
    const char *s = end;
    unsigned long long b = 0;
    if (ok) {
        while (*s == ' ')
            s++;
        b = strtoull(s, &end, 10);
        ok = end != s && (*end == 0 || *end == ' ');
        s = end;
    }
    while (ok && *s == ' ')
        s++;
    *wish = 0;
    if (ok && strncmp(s, "region ", 7) == 0) {
        s += 7;
        unsigned long long x = strtoull(s, &end, 10);
        ok = end != s && (*end == 0 || *end == ' ') && x <= (1ULL << 40);
        *wish = x;
        s = end;
    }
    while (ok && *s == ' ')
        s++;
    if (!ok || *s != 0 || a < VIDEO_SIDE_MIN || a > VIDEO_SIDE_MAX || b < VIDEO_SIDE_MIN || b > VIDEO_SIDE_MAX) {
        snprintf(err, ecap, "usage: desktop <w> <h> [region <bytes>], 16 to 4096 pixels each");
        return -1;
    }
    *w = (unsigned)a;
    *h = (unsigned)b;
    return 0;
}

/* Shows TamXOs' desktop from its region of the share on the guest's framebuffer (M69): the first text frame names the framebuffer, the scale and the region, then every generation TamXOs publishes is copied onto the framebuffer by its rectangle, each cell a square of the whole factor that fits (2 on the Lenovo, as TamXOs draws), centred, and acknowledged in the header; "at <frames>" every 5 s keeps the stream alive, and TamXOs closing the stream ends it. The console is put into graphics mode meanwhile. */
static void desktop_run(int fd, unsigned w, unsigned h, uint64_t off, uint64_t size)
{
    if (access("/dev/fb0", F_OK) != 0)
        mknod("/dev/fb0", S_IFCHR | 0600, makedev(29, 0));
    int fb = open("/dev/fb0", O_RDWR);
    if (fb < 0) {
        send_error_end(fd, "no framebuffer in the guest");
        return;
    }
    struct fb_var_screeninfo var;
    struct fb_fix_screeninfo fix;
    if (ioctl(fb, FBIOGET_VSCREENINFO, &var) != 0 || ioctl(fb, FBIOGET_FSCREENINFO, &fix) != 0) {
        send_error_end(fd, "cannot read the framebuffer's mode");
        close(fb);
        return;
    }
    if (var.bits_per_pixel != 32) {
        send_error_end(fd, "the framebuffer is not 32 bits deep");
        close(fb);
        return;
    }
    unsigned char *px = mmap(NULL, fix.smem_len, PROT_READ | PROT_WRITE, MAP_SHARED, fb, 0);
    if (px == MAP_FAILED) {
        send_error_end(fd, "cannot map the framebuffer");
        close(fb);
        return;
    }
    uint32_t *rowbuf = malloc((size_t)w * 4);
    if (rowbuf == NULL) {
        send_error_end(fd, "no memory for a row");
        munmap(px, fix.smem_len);
        close(fb);
        return;
    }
    if (access("/dev/tty0", F_OK) != 0)
        mknod("/dev/tty0", S_IFCHR | 0600, makedev(4, 0));
    int tty = open("/dev/tty0", O_RDWR);
    if (tty >= 0)
        ioctl(tty, KDSETMODE, KD_GRAPHICS);
    memset(px, 0, (size_t)fix.line_length * var.yres);
    volatile unsigned char *hdr = shm + off;
    const unsigned char *pix = (const unsigned char *)(uintptr_t)(shm + off + DESK_HEADER);
    unsigned scale = var.xres / w < var.yres / h ? var.xres / w : var.yres / h;
    if (scale == 0)
        scale = 1;
    unsigned ox = var.xres > w * scale ? (var.xres - w * scale) / 2 : 0;
    unsigned oy = var.yres > h * scale ? (var.yres - h * scale) / 2 : 0;
    int n = snprintf(answer, sizeof answer, "desktop %ux%u fb %ux%u %u scale %u region %llu %llu", w, h, var.xres, var.yres, var.bits_per_pixel, scale, (unsigned long long)off, (unsigned long long)size);
    uint64_t seen = 0, frames = 0;
    long long said = video_now_ms();
    if (send_answer(fd, answer, (size_t)n) == 0) {
        for (;;) {
            if (peer_gone(fd))
                break;
            uint64_t gen = __atomic_load_n((uint64_t *)(uintptr_t)(hdr + DESK_GEN), __ATOMIC_ACQUIRE);
            if (gen != seen) {
                uint32_t rx = *(volatile uint32_t *)(hdr + DESK_RECT_X), ry = *(volatile uint32_t *)(hdr + DESK_RECT_Y);
                uint32_t rw = *(volatile uint32_t *)(hdr + DESK_RECT_W), rh = *(volatile uint32_t *)(hdr + DESK_RECT_H);
                uint32_t stride = *(volatile uint32_t *)(hdr + DESK_STRIDE);
                if (rx < w && ry < h && stride >= w * 4 && (uint64_t)DESK_HEADER + (uint64_t)stride * h <= size) {
                    if (rw > w - rx)
                        rw = w - rx;
                    if (rh > h - ry)
                        rh = h - ry;
                    for (uint32_t y = ry; y < ry + rh; y++) {
                        memcpy(rowbuf, pix + (size_t)y * stride + (size_t)rx * 4, (size_t)rw * 4);
                        uint32_t x0 = ox + rx * scale;
                        uint32_t cols = rw * scale;
                        if (x0 >= var.xres)
                            cols = 0;
                        else if (x0 + cols > var.xres)
                            cols = var.xres - x0;
                        for (unsigned k = 0; k < scale && cols != 0; k++) {
                            uint32_t dy = oy + y * scale + k;
                            if (dy >= var.yres)
                                break;
                            uint32_t *dst = (uint32_t *)(px + (size_t)dy * fix.line_length) + x0;
                            if (scale == 1) {
                                memcpy(dst, rowbuf, (size_t)cols * 4);
                            } else {
                                for (uint32_t i = 0; i < cols; i++)
                                    dst[i] = rowbuf[i / scale];
                            }
                        }
                    }
                }
                __atomic_store_n((uint64_t *)(uintptr_t)(hdr + DESK_SEEN), gen, __ATOMIC_RELEASE);
                seen = gen;
                frames++;
            } else {
                usleep(2000);
            }
            long long now = video_now_ms();
            if (now - said >= VIDEO_ALIVE_MS) {
                said = now;
                n = snprintf(answer, sizeof answer, "at %llu", (unsigned long long)frames);
                if (send_answer(fd, answer, (size_t)n) != 0)
                    break;
            }
        }
        n = snprintf(answer, sizeof answer, "end %llu", (unsigned long long)frames);
        if (send_answer(fd, answer, (size_t)n) == 0)
            send_end(fd);
    }
    if (tty >= 0) {
        ioctl(tty, KDSETMODE, KD_TEXT);
        close(tty);
    }
    free(rowbuf);
    munmap(px, fix.smem_len);
    close(fb);
}

/* Relays the connection to 127.0.0.1:<port> in the guest, bytes both ways untouched, until either side ends (M74); when the port does not answer nothing is sent, so TamXOs sees the connection close. */
static void do_tcp(int fd, const char *rest)
{
    int port = atoi(rest);
    if (port < 1 || port > 65535)
        return;
    int t = socket(AF_INET, SOCK_STREAM, 0);
    if (t < 0)
        return;
    struct sockaddr_in a;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons((uint16_t)port);
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (connect(t, (struct sockaddr *)&a, sizeof a) != 0) {
        close(t);
        return;
    }
    /* A relay waits as long as both sides keep the connection, so the idle limit of a request does not apply. */
    struct timeval none = { 0, 0 };
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &none, sizeof none);
    static unsigned char buf[16384];
    struct pollfd p[2];
    p[0].fd = fd;
    p[0].events = POLLIN;
    p[1].fd = t;
    p[1].events = POLLIN;
    for (;;) {
        if (poll(p, 2, -1) < 0) {
            if (errno == EINTR)
                continue;
            break;
        }
        if (p[0].revents & (POLLIN | POLLHUP | POLLERR)) {
            ssize_t n = read(fd, buf, sizeof buf);
            if (n <= 0 || write_all(t, buf, (size_t)n) != 0)
                break;
        }
        if (p[1].revents & (POLLIN | POLLHUP | POLLERR)) {
            ssize_t n = read(t, buf, sizeof buf);
            if (n <= 0 || write_all(fd, buf, (size_t)n) != 0)
                break;
        }
    }
    close(t);
}

/* True when the request starts with the word w, alone or followed by a space; rest points behind it. */
static int is_command(const char *r, const char *w, const char **rest)
{
    size_t n = strlen(w);
    if (strncmp(r, w, n) != 0 || (r[n] != 0 && r[n] != ' '))
        return 0;
    *rest = r + n;
    while (**rest == ' ')
        (*rest)++;
    return 1;
}

/* Works out the answer of one request into answer; its length. */
static size_t handle(const char *r)
{
    const char *rest;
    if (is_command(r, "uname", &rest))
        return do_uname();
    if (is_command(r, "date", &rest))
        return do_date();
    if (is_command(r, "run", &rest))
        return do_run(rest);
    if (is_command(r, "sum", &rest))
        return do_sum(rest);
    if (is_command(r, "fill", &rest))
        return do_fill(rest);
    return (size_t)snprintf(answer, sizeof answer, "error: unknown command");
}

/* Reads the next framed request into req, NUL-terminated, refusing and draining one above TAMXD_REQ_MAX with an error frame; its length, -1 at the end of the stream or an error. */
static long read_request(int fd)
{
    for (;;) {
        unsigned char head[4];
        if (read_all(fd, head, 4) != 0)
            return -1;
        uint32_t n = head[0] | (uint32_t)head[1] << 8 | (uint32_t)head[2] << 16 | (uint32_t)head[3] << 24;
        if (n > TAMXD_REQ_MAX) {
            fprintf(stderr, "tamxd: request of %u bytes refused\n", n);
            while (n > 0) {
                size_t m = n > sizeof req ? sizeof req : n;
                if (read_all(fd, req, m) != 0)
                    return -1;
                n -= (uint32_t)m;
            }
            static const char big[] = "error: request too big";
            if (send_answer(fd, big, sizeof big - 1) != 0)
                return -1;
            continue;
        }
        if (read_all(fd, req, n) != 0)
            return -1;
        req[n] = 0;
        return (long)n;
    }
}

/* Answers the request of n bytes in req on fd; 1 when the connection is done (a stream ran or the peer went), 0 to read the next request. A stream answers with frames up to the end frame and closes the connection; http takes the bytes after the first newline as its body; a video is the first request of a connection and is set up by the parent (M71). */
static int handle_request(int fd, long n)
{
    unsigned char *nl = memchr(req, '\n', (size_t)n);
    size_t first = nl != NULL ? (size_t)(nl - req) : (size_t)n;
    const char *rest;
    if (first > 0 && req[first - 1] == '\r')
        req[first - 1] = 0;
    req[first] = 0;
    if (is_command((const char *)req, "stream", &rest)) {
        do_stream(fd, rest);
        return 1;
    }
    if (is_command((const char *)req, "video", &rest) || is_command((const char *)req, "desktop", &rest)) {
        send_error_end(fd, "video and desktop must be the first request of a connection");
        return 1;
    }
    if (is_command((const char *)req, "tcp", &rest)) {
        do_tcp(fd, rest);
        return 1;
    }
    if (is_command((const char *)req, "http", &rest)) {
        const unsigned char *body = nl != NULL ? nl + 1 : req + n;
        do_http(fd, rest, (const char *)body, (size_t)(req + n - body));
        return 1;
    }
    /* A request ends at its first zero byte or line end, so a stray newline changes nothing. */
    for (long k = 0; k < n; k++)
        if (req[k] == '\n' || req[k] == '\r')
            req[k] = 0;
    size_t len = handle((const char *)req);
    return send_answer(fd, answer, len) != 0;
}

/* Serves one connection request by request until the peer ends it. */
static void serve(int fd)
{
    for (;;) {
        long n = read_request(fd);
        if (n < 0 || handle_request(fd, n) != 0)
            return;
    }
}

/* Listens on vsock port 5000, or with -t <port> on that TCP port of 127.0.0.1 for tests outside a guest; since M71 a child serves each connection and the parent keeps the videos' regions of the share. */
int main(int argc, char **argv)
{
    signal(SIGPIPE, SIG_IGN);
    setenv("PATH", "/sbin:/bin:/usr/sbin:/usr/bin", 0);
    int tcp = argc == 3 && strcmp(argv[1], "-t") == 0 ? atoi(argv[2]) : 0;
    int s = socket(tcp ? AF_INET : AF_VSOCK, SOCK_STREAM, 0);
    if (s < 0) {
        perror("tamxd: socket");
        return 1;
    }
    struct sockaddr_vm a;
    struct sockaddr_in t;
    memset(&a, 0, sizeof a);
    a.svm_family = AF_VSOCK;
    a.svm_cid = VMADDR_CID_ANY;
    a.svm_port = TAMXD_PORT;
    memset(&t, 0, sizeof t);
    t.sin_family = AF_INET;
    t.sin_port = htons((uint16_t)tcp);
    t.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int on = 1;
    if (tcp)
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
    if ((tcp ? bind(s, (struct sockaddr *)&t, sizeof t) : bind(s, (struct sockaddr *)&a, sizeof a)) != 0) {
        perror("tamxd: bind");
        return 1;
    }
    if (listen(s, 4) != 0) {
        perror("tamxd: listen");
        return 1;
    }
    fprintf(stderr, "tamxd: listening on %s port %d\n", tcp ? "tcp" : "vsock", tcp ? tcp : TAMXD_PORT);
    for (;;) {
        int c = accept(s, NULL, NULL);
        if (c < 0) {
            if (errno != EINTR)
                perror("tamxd: accept");
            continue;
        }
        struct timeval idle = { TAMXD_IDLE_SECONDS, 0 };
        struct timeval stall = { TAMXD_SEND_SECONDS, 0 };
        setsockopt(c, SOL_SOCKET, SO_RCVTIMEO, &idle, sizeof idle);
        setsockopt(c, SOL_SOCKET, SO_SNDTIMEO, &stall, sizeof stall);
        video_reap_children();
        /* The first request is read here, so that a video gets its region of the share from the parent's table before a child of its own takes the connection (M71); every connection gets a child, so streams run side by side. */
        long n = read_request(c);
        if (n < 0) {
            close(c);
            continue;
        }
        struct video v;
        memset(&v, 0, sizeof v);
        const char *vsrc = NULL, *rest;
        char err[160];
        int video = 0, bad = 0, slot = -1;
        int desk = 0;
        unsigned dw = 0, dh = 0;
        uint64_t doff = 0, dsize = 0;
        if (is_command((const char *)req, "desktop", &rest)) {
            desk = 1;
            unsigned char *nl = memchr(req, '\n', (size_t)n);
            if (nl != NULL) {
                *nl = 0;
                if (nl > req && nl[-1] == '\r')
                    nl[-1] = 0;
            }
            uint64_t wish = 0;
            bad = desktop_parse(rest, &dw, &dh, &wish, err, sizeof err) != 0;
            if (!bad && shm_open_bar() != 0) {
                bad = 1;
                snprintf(err, sizeof err, "no shared memory");
            }
            if (!bad) {
                uint64_t need = ((uint64_t)DESK_HEADER + (uint64_t)dw * dh * 4 + 4095) & ~(uint64_t)4095;
                if (wish < need)
                    wish = need;
                wish = (wish + 4095) & ~(uint64_t)4095;
                if (wish > shm_size) {
                    bad = 1;
                    snprintf(err, sizeof err, "share too small, %llu MiB needed", (unsigned long long)((wish + (1u << 20) - 1) >> 20));
                }
            }
            if (!bad) {
                int64_t o = video_region_find(wish, wish, &dsize);
                if (o < 0) {
                    bad = 1;
                    snprintf(err, sizeof err, "no room in the share");
                } else {
                    doff = (uint64_t)o;
                }
            }
            if (!bad) {
                for (int k = 0; k < VIDEO_REGIONS && slot < 0; k++)
                    if (regions[k].pid == 0)
                        slot = k;
                if (slot < 0) {
                    bad = 1;
                    snprintf(err, sizeof err, "too many videos");
                } else {
                    regions[slot].pid = -1;
                    regions[slot].off = doff;
                    regions[slot].size = dsize;
                }
            }
        } else if (is_command((const char *)req, "video", &rest)) {
            video = 1;
            unsigned char *nl = memchr(req, '\n', (size_t)n);
            if (nl != NULL) {
                *nl = 0;
                if (nl > req && nl[-1] == '\r')
                    nl[-1] = 0;
            }
            bad = video_parse(rest, &v, &vsrc, err, sizeof err) != 0 || video_region(&v, err, sizeof err) != 0;
            if (!bad) {
                for (int k = 0; k < VIDEO_REGIONS && slot < 0; k++)
                    if (regions[k].pid == 0)
                        slot = k;
                if (slot < 0) {
                    bad = 1;
                    snprintf(err, sizeof err, "too many videos");
                } else {
                    regions[slot].pid = -1;
                    regions[slot].off = v.region_off;
                    regions[slot].size = v.region;
                }
            }
        }
        pid_t pid = fork();
        if (pid == 0) {
            close(s);
            if (video) {
                if (bad)
                    send_error_end(c, err);
                else
                    video_run(c, &v, vsrc);
            } else if (desk) {
                if (bad)
                    send_error_end(c, err);
                else
                    desktop_run(c, dw, dh, doff, dsize);
            } else if (handle_request(c, n) == 0) {
                serve(c);
            }
            close(c);
            _exit(0);
        }
        if (pid > 0 && slot >= 0)
            regions[slot].pid = pid;
        if (pid < 0) {
            perror("tamxd: fork");
            if (slot >= 0)
                regions[slot].pid = 0;
        }
        close(c);
    }
}
