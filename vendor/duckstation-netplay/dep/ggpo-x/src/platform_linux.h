/* -----------------------------------------------------------------------
 * GGPO.net (http://ggpo.net)  -  Copyright 2009 GroundStorm Studios, LLC.
 *
 * Use of this software is governed by the MIT license that can be found
 * in the LICENSE file.
 */

#ifndef _GGPO_LINUX_H_
#define _GGPO_LINUX_H_

#include <stdio.h>
#include <stdarg.h>
#include <sys/types.h>
#include <sys/stat.h>
#include <unistd.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <time.h>
#include <algorithm>
#include <cstdint>
#include <errno.h>
#include <limits.h>
#include <signal.h>

class Platform {
public:  // types
   typedef pid_t ProcessID;

public:  // functions
   static ProcessID GetProcessID() { return getpid(); }
   static void AssertFailed(char *msg) { fprintf(stderr, "%s\n", msg); }
   static uint32_t GetCurrentTimeMS();
   static int GetConfigInt(const char* name);
   static bool GetConfigBool(const char* name);
};

template <size_t N, typename... Args>
inline int sprintf_s(char (&buffer)[N], const char* format, Args... args) {
   return snprintf(buffer, N, format, args...);
}

template <size_t N>
inline int strcpy_s(char (&destination)[N], const char* source) {
   snprintf(destination, N, "%s", source);
   return 0;
}

inline int sprintf_s(char* buffer, size_t size, const char* format, ...) {
   va_list args;
   va_start(args, format);
   const int result = vsnprintf(buffer, size, format, args);
   va_end(args);
   return result;
}

inline int vsprintf_s(char* buffer, size_t size, const char* format, va_list args) {
   return vsnprintf(buffer, size, format, args);
}

inline int fopen_s(FILE** file, const char* path, const char* mode) {
   *file = fopen(path, mode);
   return *file ? 0 : errno;
}

inline int strncat_s(char* destination, size_t remaining, const char* source, size_t count) {
   if (remaining == 0)
      return EINVAL;
   const size_t length = std::min(count, remaining - 1);
   strncat(destination, source, length);
   return 0;
}

#ifndef MAX_PATH
#define MAX_PATH PATH_MAX
#endif
#ifndef FALSE
#define FALSE 0
#define TRUE 1
#endif

inline void OutputDebugStringA(const char* message) {
   fputs(message, stderr);
}

inline void DebugBreak() {
   raise(SIGTRAP);
}

inline int CreateDirectoryA(const char* path, void*) {
   return mkdir(path, 0755);
}

#endif
