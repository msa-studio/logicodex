/* =========================================================================
 * Logicodex Actor Runtime — C backend (pthread)
 * -------------------------------------------------------------------------
 * SECURITY / TRUST MODEL (read before editing):
 *   This file is a FIXED, AUDITED artifact. It is NOT generated from user
 *   input and user .ldx programs can never inject C here. The attack surface
 *   is exactly this reviewed code, nothing more.
 *
 *   This runtime is a C-specific BACKEND for one OS primitive: threading.
 *   It does NOT define Logicodex semantics. Actor ownership / capability /
 *   lifetime rules live in Logicodex (L1/L2); this file only does the
 *   mechanical pthread work. The backend is swappable (e.g. a future native
 *   Logicodex threading layer) without changing any semantics.
 *
 *   MINIMAL BOUNDARY — this runtime may ONLY:
 *     - create/join OS threads (pthread)
 *     - (later) channel buffers via mutex + condvar
 *   It must NEVER do file I/O, networking, process exec, or anything else.
 *
 * ERROR PROVENANCE (for the future Logicodex error-code system):
 *   Return values encode WHERE a failure originated so callers / the future
 *   error-code mapper can classify it. Negative = failure. Compiled code checks
 *   every status and stops the program with `logicodex-rt:1008` when it is
 *   negative, so no program continues after a failure here.
 *     >= 0                : success
 *     LX_ERR_C_RUNTIME    : failure inside this C runtime (e.g. bad args)
 *     LX_ERR_OS           : failure from the OS/pthread layer (errno-backed)
 *   (Logicodex-semantic and link/build origins are signalled elsewhere, not
 *   here — this file is the C-runtime/OS boundary only.)
 *
 * OBSERVABILITY:
 *   If the environment variable LOGICODEX_RUNTIME_TRACE is set (any value),
 *   spawn/join operations print a short trace line to stderr. Off by default.
 * ========================================================================= */

#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Error provenance codes (negative). Kept small and explicit; the full
 * error-code system will map these to richer codes later. Each names the
 * LAYER the failure came from so the future mapper can classify it. */
#define LX_ERR_C_RUNTIME      (-101) /* origin: this C runtime (generic)     */
#define LX_ERR_OS             (-102) /* origin: OS/pthread (pthread_* failed) */
#define LX_ERR_INVALID_ENTRY  (-103) /* origin: C runtime — spawn(NULL)      */
#define LX_ERR_INVALID_HANDLE (-104) /* origin: C runtime — bad channel or counter */
#define LX_ERR_INVALID_ARG    (-105) /* origin: C runtime — bad arg (capacity/out) */

/* The number of running actors with one name. The compiler owns one such global
 * for each actor name and gives its address to spawn and join; the runtime never
 * sees a name. It is only read and written with lx_actors_lock held. */
typedef int64_t lx_actor_count;

/* Channel handle = a malloc'd channel struct pointer reinterpreted as i64.
 * This static assert guarantees the pointer fits the handle width. */
_Static_assert(sizeof(void *) <= sizeof(int64_t),
               "pointer does not fit in i64 channel handle");

/* An actor entry is a plain niladic function: `void __actor_<name>(void)`.
 * Logicodex lowers each actor body to exactly this shape, so the runtime
 * needs no knowledge of names, signatures, or program structure. */
typedef void (*lx_actor_entry)(void);

/* An actor with arguments takes a pointer to them, one 64-bit word each. The
 * compiler makes this function; the runtime never reads the words. */
typedef void (*lx_actor_entry_ctx)(void *words);

/* What a new thread needs. It lives on the heap with its own copy of the
 * arguments, because the function that spawned the actor can return first. */
typedef struct {
    lx_actor_entry entry;         /* set for an actor without arguments */
    lx_actor_entry_ctx entry_ctx; /* set for an actor with arguments    */
    lx_actor_count *running;
    int64_t words[];
} lx_actor_start;

static pthread_mutex_t lx_actors_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t lx_actor_ended = PTHREAD_COND_INITIALIZER;

/* The counter of the actor that this thread runs; NULL in the main thread. */
static __thread lx_actor_count *lx_own_count = NULL;

/* Trace helper — no-op unless LOGICODEX_RUNTIME_TRACE is set. Atomic, because
 * any actor can be the first to ask; each of them stores the same answer. */
static int lx_trace_enabled(void) {
    static _Atomic int cached = -1;
    if (cached == -1) {
        cached = getenv("LOGICODEX_RUNTIME_TRACE") != NULL ? 1 : 0;
    }
    return cached;
}

static void lx_actor_finished(lx_actor_count *running) {
    pthread_mutex_lock(&lx_actors_lock);
    *running -= 1;
    pthread_cond_broadcast(&lx_actor_ended);
    pthread_mutex_unlock(&lx_actors_lock);
}

static void *lx_actor_main(void *arg) {
    lx_actor_start *start = (lx_actor_start *)arg;
    lx_actor_count *running = start->running;
    lx_own_count = running;
    /* The report of a full stack (error 1009) needs a stack of its own. This one
     * is part of the first frame, so it is never in the part that is full. If the
     * call fails, a full stack ends with signal 11. */
    char spare[32768];
    stack_t report = {.ss_sp = spare, .ss_size = sizeof spare};
    sigaltstack(&report, NULL);
    if (start->entry_ctx != NULL) {
        start->entry_ctx(start->words);
    } else {
        start->entry();
    }
    free(start);
    lx_actor_finished(running);
    return NULL;
}

/* Starts a detached thread: nothing is left to release when the actor ends. The
 * actor is counted before its thread exists, so a join after this call waits. */
static int64_t lx_start(lx_actor_start *start) {
    lx_actor_count *running = start->running;
    pthread_attr_t attr;
    if (pthread_attr_init(&attr) != 0) {
        free(start);
        return LX_ERR_OS;
    }
    int rc = pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
    if (rc == 0) {
        pthread_mutex_lock(&lx_actors_lock);
        *running += 1;
        pthread_mutex_unlock(&lx_actors_lock);
        pthread_t tid;
        rc = pthread_create(&tid, &attr, lx_actor_main, start);
        if (rc != 0) {
            lx_actor_finished(running);
        }
    }
    pthread_attr_destroy(&attr);
    if (rc != 0) {
        free(start);
    }
    if (lx_trace_enabled())
        fprintf(stderr, "[lx-rt] spawn: rc=%d\n", rc);
    return rc == 0 ? 0 : LX_ERR_OS;
}

/* logicodex_spawn(entry, running) -> i64
 *   entry   : a `void (*)(void)` actor function.
 *   running : the counter of this actor name.
 *   return  : 0, or a provenance-coded error (LX_ERR_*). */
int64_t logicodex_spawn(void *entry, lx_actor_count *running) {
    if (entry == NULL || running == NULL) {
        return LX_ERR_INVALID_ENTRY;
    }
    lx_actor_start *start = (lx_actor_start *)calloc(1, sizeof(lx_actor_start));
    if (start == NULL) {
        return LX_ERR_C_RUNTIME;
    }
    start->entry = (lx_actor_entry)entry;
    start->running = running;
    return lx_start(start);
}

/* logicodex_spawn_ctx(entry, words, size, running) -> i64
 *   entry : a `void (*)(void *words)` actor function.
 *   words : the arguments; read only during this call.
 *   size  : their size in bytes. */
int64_t logicodex_spawn_ctx(void *entry, const void *words, int64_t size,
                            lx_actor_count *running) {
    if (entry == NULL || running == NULL) {
        return LX_ERR_INVALID_ENTRY;
    }
    if (words == NULL || size <= 0
        || (uint64_t)size > SIZE_MAX - sizeof(lx_actor_start)) {
        return LX_ERR_INVALID_ARG;
    }
    lx_actor_start *start =
        (lx_actor_start *)malloc(sizeof(lx_actor_start) + (size_t)size);
    if (start == NULL) {
        return LX_ERR_C_RUNTIME;
    }
    start->entry = NULL;
    start->entry_ctx = (lx_actor_entry_ctx)entry;
    start->running = running;
    memcpy(start->words, words, (size_t)size);
    return lx_start(start);
}

/* logicodex_join(running) -> i64
 *   Waits until no actor with this counter runs; with none it returns at once.
 *   An actor that waits for its own name would wait for itself: an error. */
int64_t logicodex_join(lx_actor_count *running) {
    if (running == NULL || running == lx_own_count) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] join: an actor waits for itself\n");
        return LX_ERR_INVALID_HANDLE;
    }
    pthread_mutex_lock(&lx_actors_lock);
    while (*running > 0) {
        pthread_cond_wait(&lx_actor_ended, &lx_actors_lock);
    }
    pthread_mutex_unlock(&lx_actors_lock);
    if (lx_trace_enabled())
        fprintf(stderr, "[lx-rt] join: done\n");
    return 0;
}

/* =========================================================================
 * Channel B.1 — SPSC bounded blocking channel (i64 messages)
 * -------------------------------------------------------------------------
 * SCOPE (B.1, deliberately minimal — channel is where runtimes rot):
 *   - single producer, single consumer
 *   - bounded ring buffer of i64
 *   - BLOCKING send (waits while full), BLOCKING recv (waits while empty)
 *   NOT in B.1: timeout, close/drop/shutdown, select, MPSC, broadcast.
 *
 * MEMORY: create() malloc's the channel; B.1 has NO free/close (documented
 * leak — the OS reclaims at process exit). A half-baked free risks more races
 * than a small leak at exit, so it is deferred until a real close/drop design.
 *
 * HANDLE: the channel pointer is reinterpreted as an i64 handle (see the
 * _Static_assert above). The runtime never sees a channel name — a
 * channel lives in an ordinary variable of the type Channel, which the
 * compiler never lets an integer become.
 *
 * BOUNDARY: this code may only malloc + use pthread mutex/condvar + an i64
 * buffer. No file/network/exec.
 * ========================================================================= */

typedef struct {
    int64_t *buf;          /* ring buffer of capacity slots                 */
    int64_t capacity;      /* number of slots                               */
    int64_t count;         /* current number of queued items                */
    int64_t head;          /* next index to read                            */
    int64_t tail;          /* next index to write                           */
    pthread_mutex_t mutex; /* guards all fields above                       */
    pthread_cond_t not_full;  /* signalled when an item is removed          */
    pthread_cond_t not_empty; /* signalled when an item is added            */
} lx_channel;

/* logicodex_channel_create(capacity) -> i64 handle
 *   capacity : number of i64 slots (> 0).
 *   return   : >= 0 opaque handle (channel pointer as i64),
 *              < 0  provenance-coded error (LX_ERR_*). */
int64_t logicodex_channel_create(int64_t capacity) {
    if (capacity <= 0) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_create: capacity %ld <= 0 -> INVALID_ARG\n",
                    (long)capacity);
        return LX_ERR_INVALID_ARG; /* provenance: C runtime */
    }
    /* Guard against absurd capacities that would overflow the allocation. */
    if ((uint64_t)capacity > (SIZE_MAX / sizeof(int64_t))) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_create: capacity too large -> INVALID_ARG\n");
        return LX_ERR_INVALID_ARG; /* provenance: C runtime */
    }
    lx_channel *ch = (lx_channel *)malloc(sizeof(lx_channel));
    if (ch == NULL) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_create: malloc failed -> C_RUNTIME\n");
        return LX_ERR_C_RUNTIME; /* provenance: C runtime */
    }
    ch->buf = (int64_t *)malloc((size_t)capacity * sizeof(int64_t));
    if (ch->buf == NULL) {
        free(ch);
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_create: buffer malloc failed -> C_RUNTIME\n");
        return LX_ERR_C_RUNTIME; /* provenance: C runtime */
    }
    ch->capacity = capacity;
    ch->count = 0;
    ch->head = 0;
    ch->tail = 0;
    if (pthread_mutex_init(&ch->mutex, NULL) != 0
        || pthread_cond_init(&ch->not_full, NULL) != 0
        || pthread_cond_init(&ch->not_empty, NULL) != 0) {
        free(ch->buf);
        free(ch);
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_create: pthread init failed -> OS\n");
        return LX_ERR_OS; /* provenance: OS/pthread */
    }
    if (lx_trace_enabled())
        fprintf(stderr, "[lx-rt] channel_create: capacity=%ld handle=%p\n",
                (long)capacity, (void *)ch);
    return (int64_t)(intptr_t)ch;
}

/* logicodex_channel_send(handle, value) -> i64 status
 *   Blocks while the channel is full. Returns 0 on success, or LX_ERR_*. */
int64_t logicodex_channel_send(int64_t handle, int64_t value) {
    if (handle <= 0) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_send: invalid handle -> INVALID_HANDLE\n");
        return LX_ERR_INVALID_HANDLE; /* provenance: C runtime */
    }
    lx_channel *ch = (lx_channel *)(intptr_t)handle;
    pthread_mutex_lock(&ch->mutex);
    while (ch->count == ch->capacity) {
        pthread_cond_wait(&ch->not_full, &ch->mutex); /* blocking send */
    }
    ch->buf[ch->tail] = value;
    ch->tail = (ch->tail + 1) % ch->capacity;
    ch->count += 1;
    pthread_cond_signal(&ch->not_empty);
    pthread_mutex_unlock(&ch->mutex);
    if (lx_trace_enabled())
        fprintf(stderr, "[lx-rt] channel_send: value=%ld handle=%p\n",
                (long)value, (void *)ch);
    return 0;
}

/* logicodex_channel_recv(handle, out) -> i64 status
 *   Blocks while the channel is empty. Writes the received value to *out.
 *   Returns 0 on success, or LX_ERR_*. */
int64_t logicodex_channel_recv(int64_t handle, int64_t *out) {
    if (handle <= 0) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_recv: invalid handle -> INVALID_HANDLE\n");
        return LX_ERR_INVALID_HANDLE; /* provenance: C runtime */
    }
    if (out == NULL) {
        if (lx_trace_enabled())
            fprintf(stderr, "[lx-rt] channel_recv: NULL out -> INVALID_ARG\n");
        return LX_ERR_INVALID_ARG; /* provenance: C runtime */
    }
    lx_channel *ch = (lx_channel *)(intptr_t)handle;
    pthread_mutex_lock(&ch->mutex);
    while (ch->count == 0) {
        pthread_cond_wait(&ch->not_empty, &ch->mutex); /* blocking recv */
    }
    int64_t value = ch->buf[ch->head];
    ch->head = (ch->head + 1) % ch->capacity;
    ch->count -= 1;
    pthread_cond_signal(&ch->not_full);
    pthread_mutex_unlock(&ch->mutex);
    *out = value;
    if (lx_trace_enabled())
        fprintf(stderr, "[lx-rt] channel_recv: value=%ld handle=%p\n",
                (long)value, (void *)ch);
    return 0;
}
