/* Matched-build ABI. Only the owner thread calls these functions. */
#ifndef TERTIUM_IOS_H
#define TERTIUM_IOS_H
#include <stdint.h>

typedef struct TertiumIOSSession TertiumIOSSession;

/* The callback posts an ID from any thread, possibly after close. Never dispatch inline. */
typedef void (*TertiumIOSWake)(uint64_t registration);
/* The app supplies this symbol. On success it also writes a positive session ID. */
TertiumIOSSession *tertium_ios_open(uint64_t registration, TertiumIOSWake wake, uint32_t *session_id);
/* UTF-8 JSON batch or {"rejected":true}. NULL means stop the session. */
char *tertium_ios_dispatch(TertiumIOSSession *session, const char *event);
/* Close consumes the handle. Free consumes one response. NULL is a no-op. */
void tertium_ios_close(TertiumIOSSession *session);
void tertium_ios_free(char *response);
#endif
