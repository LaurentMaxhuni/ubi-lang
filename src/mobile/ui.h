#pragma once
#include <stdint.h>

// One owner per screen. All calls are serialized on the platform UI thread.
typedef struct UbiScreen UbiScreen;
UbiScreen *ubi_ui_create(void);
void ubi_ui_destroy(UbiScreen *screen);
// Null input initializes or refreshes the model. Otherwise pass one UTF-8 JSON event.
// {"tag":"Save"} returns {"state":model} outside a modal. Restore by passing
// that reply as the first input to a fresh screen. Copy bytes before reuse.
// The returned null-terminated JSON stays valid until the next call or destroy.
const char *ubi_ui_send(UbiScreen *screen, const uint8_t *input, uint32_t length);
