/* -----------------------------------------------------------------------
 * GGPO.net (http://ggpo.net)  -  Copyright 2009 GroundStorm Studios, LLC.
 *
 * Use of this software is governed by the MIT license that can be found
 * in the LICENSE file.
 */

#include "platform_linux.h"

uint32_t Platform::GetCurrentTimeMS() {
    struct timespec current;
    clock_gettime(CLOCK_MONOTONIC, &current);
    return static_cast<uint32_t>((current.tv_sec * 1000ULL) + (current.tv_nsec / 1000000ULL));
}

int Platform::GetConfigInt(const char* name) {
    const char* value = getenv(name);
    return value ? atoi(value) : 0;
}

bool Platform::GetConfigBool(const char* name) {
    const char* value = getenv(name);
    return value && (atoi(value) != 0 || strcasecmp(value, "true") == 0);
}

