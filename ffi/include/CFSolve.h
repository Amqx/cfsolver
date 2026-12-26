#ifndef CFSOLVE_H
#define CFSOLVE_H

#include <stdint.h>

#pragma clang assume_nonnull begin

typedef struct CFSBrowser CFSBrowser;
typedef struct CFSTask CFSTask;

typedef enum __attribute__((enum_extensibility(closed))) CFSStatus : int32_t {
    CFSStatusOK = 0,
    /// Invalid profile or arguments.
    CFSStatusConfig = 1,
    /// A request failed.
    CFSStatusNetwork = 2,
    /// Cloudflare refused the answers; a new solve may succeed.
    CFSStatusRejected = 3,
    /// The page answered with an error and no challenge.
    CFSStatusBlocked = 4,
    /// The page answered without a challenge.
    CFSStatusNotChallenged = 5,
    /// The challenge is one this build cannot handle.
    CFSStatusUnsupported = 6,
    CFSStatusTimedOut = 7,
    CFSStatusCancelled = 8,
    /// The solver panicked.
    CFSStatusInternal = 9,
} CFSStatus;

/// Called once per solve, on a solver thread. `text` is valid only during the call. On success it
/// is JSON, `{"url": String, "setCookies": [String]}`, otherwise a description of the failure.
typedef void (*CFSCallback)(void *_Nullable context, CFSStatus status, const char *text);

/// Loads the profile at `path` and the answers it names. On failure returns NULL and sets `error`
/// to a string to release with `cfs_string_free`.
CFSBrowser *_Nullable cfs_browser_load(const char *path, char *_Nullable *_Nonnull error);
/// The profile's user agent, or NULL. Release it with `cfs_string_free`.
char *_Nullable cfs_browser_user_agent(const CFSBrowser *browser);
/// Solves in progress keep what they need, so this may be called while they run.
void cfs_browser_free(CFSBrowser *_Nullable browser);

/// Navigates to `url` and clears its challenge page. Release the task with `cfs_task_free`.
CFSTask *cfs_clear(const CFSBrowser *browser, const char *url, uint32_t timeout_ms,
                   void *_Nullable context, CFSCallback callback);
/// Stops the solve. The callback still runs, with `CFSStatusCancelled` unless it had finished.
void cfs_task_cancel(const CFSTask *task);
/// Releases the task without stopping the solve.
void cfs_task_free(CFSTask *_Nullable task);

void cfs_string_free(char *_Nullable string);

#pragma clang assume_nonnull end

#endif
