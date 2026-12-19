/* Matched-build ABI. Only the owner thread calls these functions. */
#ifndef TERTIUM_WINDOWS_H
#define TERTIUM_WINDOWS_H
#include <stdint.h>

typedef struct TertiumWindowsSession TertiumWindowsSession;

/* The callback posts an ID from any thread, possibly after close. Never dispatch inline. */
typedef void (*TertiumWindowsWake)(uint64_t registration);
/* The app supplies this symbol. On success it also writes a positive session ID. */
TertiumWindowsSession *tertium_windows_open(uint64_t registration, TertiumWindowsWake wake, uint32_t *session_id);
/* UTF-8 JSON batch or {"rejected":true}. NULL means stop the session. */
char *tertium_windows_dispatch(TertiumWindowsSession *session, const char *event);
/* Close consumes the handle. Free consumes one response. NULL is a no-op. */
void tertium_windows_close(TertiumWindowsSession *session);
void tertium_windows_free(char *response);
#endif