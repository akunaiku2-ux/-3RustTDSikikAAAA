#include "td/telegram/td_json_client.h"

/* Link-only on Android; getOption("version") is synchronous and needs no account. */
int main(void) {
    return td_execute("{\"@type\":\"getOption\",\"name\":\"version\"}") == 0;
}
