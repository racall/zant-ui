/* Zant UI platform C ABI, implemented by the sources in platform/macos/
 * (AppKit) and platform/windows/ (Win32). An app has a main
 * window (the first one created; closing it ends the app) and may open more
 * (panels, tool windows) on the UI thread; zant_window_run runs the event
 * loop for all of them. Coordinates are logical points; dpr converts to
 * pixels. */
#ifndef ZANT_PLATFORM_H
#define ZANT_PLATFORM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct ZantCanvas ZantCanvas;
typedef struct ZantWindow ZantWindow;

enum {
    ZANT_EVENT_POINTER_MOVE = 1,
    ZANT_EVENT_POINTER_DOWN = 2,
    ZANT_EVENT_POINTER_UP = 3,
    ZANT_EVENT_POINTER_ENTER = 4,
    ZANT_EVENT_POINTER_LEAVE = 5,
    ZANT_EVENT_KEY_DOWN = 6,
    ZANT_EVENT_KEY_UP = 7,
    ZANT_EVENT_TEXT_INPUT = 8,
    ZANT_EVENT_COMPOSITION = 9,
    ZANT_EVENT_WINDOW_RESIZE = 10,
    ZANT_EVENT_WINDOW_FOCUS = 11,
    ZANT_EVENT_WINDOW_BLUR = 12,
    ZANT_EVENT_WINDOW_CLOSE = 13,
    ZANT_EVENT_SCROLL = 14,
    /* Close button / ⌘W / Quit / Alt+F4: the handler returns non-zero to veto.
       ZantEvent.button is 1 when the whole app is asked to quit (⌘Q, the
       Dock menu, logout) rather than this window closed. */
    ZANT_EVENT_WINDOW_CLOSE_REQUEST = 15,
    /* the system switched between light and dark appearance */
    ZANT_EVENT_APPEARANCE_CHANGE = 16,
};

enum {
    ZANT_KEY_LEFT = 0x1101,
    ZANT_KEY_RIGHT = 0x1102,
    ZANT_KEY_UP = 0x1103,
    ZANT_KEY_DOWN = 0x1104,
    ZANT_KEY_HOME = 0x1105,
    ZANT_KEY_END = 0x1106,
    ZANT_KEY_BACKSPACE = 0x1107,
    ZANT_KEY_DELETE = 0x1108,
    ZANT_KEY_ESCAPE = 0x1109,
    ZANT_KEY_TAB = 0x110A,
    ZANT_KEY_ENTER = 0x110B,
    ZANT_KEY_PAGE_UP = 0x110C,
    ZANT_KEY_PAGE_DOWN = 0x110D,
    ZANT_KEY_SPACE = 0x20, /* also delivered as ' ' */
    ZANT_KEY_F1 = 0x1110,  /* F1 … F12 = ZANT_KEY_F1 + 0 … 11 */
    ZANT_KEY_F12 = 0x111B,
};

enum {
    ZANT_MOD_SHIFT = 1 << 0,
    ZANT_MOD_CONTROL = 1 << 1,
    ZANT_MOD_ALT = 1 << 2,
    ZANT_MOD_META = 1 << 3,
    ZANT_MOD_CAPS_LOCK = 1 << 4,
};

enum {
    ZANT_POINTER_BUTTON_LEFT = 0,
    ZANT_POINTER_BUTTON_RIGHT = 1,
    ZANT_POINTER_BUTTON_MIDDLE = 2,
};

enum {
    ZANT_WINDOW_NATIVE = 0,
    ZANT_WINDOW_HIDDEN_TITLEBAR = 1,
    ZANT_WINDOW_BORDERLESS = 2,
    /* Floating panel (a quick-access popup): no title bar, system rounded
       corners and shadow, above normal windows, no Dock / taskbar entry; on
       macOS it takes keyboard focus without activating the app, so the app
       the user was in stays frontmost. */
    ZANT_WINDOW_PANEL = 3,
    /* Full-screen cover (screenshot / selection UIs): borderless, opaque, no
       shadow, above everything including the menu bar / taskbar and
       full-screen apps, no Dock / taskbar entry, not movable; takes the
       keyboard without activating the app (macOS). Sized with
       zant_window_cover_screen. */
    ZANT_WINDOW_OVERLAY = 4,
};

/* zant_window_place: where in the work area (screen minus menu bar, Dock and
   taskbar) of the screen under the pointer. */
enum {
    ZANT_PLACE_CENTER = 0,
    ZANT_PLACE_TOP_LEFT = 1,
    ZANT_PLACE_TOP_RIGHT = 2,
    ZANT_PLACE_BOTTOM_LEFT = 3,
    ZANT_PLACE_BOTTOM_RIGHT = 4,
    /* the corner by the status bar / tray icons: top right on macOS (under
       the menu bar), bottom right on Windows (above the taskbar; follows a
       taskbar moved to another edge) */
    ZANT_PLACE_TRAY_CORNER = 5,
    /* by the pointer: the window's top left `margin` right of / below it,
       flipped to the other side where it would not fit, kept in the work
       area (popups opened by a hotkey, like clipboard managers do) */
    ZANT_PLACE_POINTER = 6,
};

enum {
    ZANT_CURSOR_ARROW = 0,
    ZANT_CURSOR_POINTING_HAND = 1,
    ZANT_CURSOR_IBEAM = 2,
    ZANT_CURSOR_CROSSHAIR = 3,
    ZANT_CURSOR_RESIZE_HORIZONTAL = 4, /* splitters: drag left / right */
    ZANT_CURSOR_RESIZE_VERTICAL = 5,   /* drag up / down */
    ZANT_CURSOR_GRAB = 6,              /* open hand (pannable content) */
    ZANT_CURSOR_GRABBING = 7,          /* closed hand (panning) */
    ZANT_CURSOR_NOT_ALLOWED = 8,
};

/* Answers of ZantHost.titlebar_hit (app-drawn title bars on Windows). */
enum {
    ZANT_HIT_CLIENT = 0,
    ZANT_HIT_CAPTION = 1,  /* drag to move, double click to maximize */
    ZANT_HIT_MAXIMIZE = 2, /* the app-drawn maximize button (Win11 snap layouts) */
};

typedef struct ZantWindowOptions {
    int style;
    float width;
    float height;
    float min_width;
    float min_height;
    uint32_t background;
    int resizable;
    int always_on_top;
    int movable_by_background;
    int center;
    /* hidden_titlebar only: height of the app's own title bar (0 = system
       default); the traffic lights are centred in it on macOS, the drawn
       caption buttons fill it on Windows. */
    float titlebar_height;
    /* create without showing it (zant_window_set_visible / activate later) */
    int hidden;
    /* not shown when the system opened the app at login (zant_app_launched_at_login) */
    int hidden_at_login;
} ZantWindowOptions;

typedef struct ZantEvent {
    int type;
    float x;
    float y;
    float scroll_x;
    float scroll_y;
    int button;
    int key;
    int modifiers;
    int is_repeat;
    const char *text;
    size_t text_len;
    size_t selection_start;
    size_t selection_end;
    int width;
    int height;
    float dpr;
} ZantEvent;

/* Call at most once, synchronously inside draw, after obtaining the runtime.
 * A skipped draw must not resize or acquire a back buffer. */
typedef ZantCanvas *(*ZantBeginFrame)(void *context);

typedef struct ZantHost {
    void *userdata;
    /* Returns 1 after painting, 0 if unavailable, -1 on a busy host. */
    int (*draw)(void *userdata, ZantBeginFrame begin, void *context,
                float width, float height, float dpr);
    /* Presentation submitted, next redraw scheduled, latest completed
       Metal presentation latency in microseconds (-1 when unavailable). */
    void (*frame_done)(void *userdata, int present, int redraw, int64_t latency_us);
    int (*event)(void *userdata, const ZantEvent *event);
    int (*ime_rect)(void *userdata, float *x, float *y, float *width, float *height);
    int (*next_frame_delay)(void *userdata);
    /* ZANT_HIT_* for a point in logical window coordinates (may be NULL). */
    int (*titlebar_hit)(void *userdata, float x, float y);
    /* Called on the UI thread after zant_window_post_wake (may be NULL). */
    void (*wake)(void *userdata);
} ZantHost;

ZantWindow *zant_window_create(const char *title, const ZantWindowOptions *options,
                               const ZantHost *host);
/* UI thread: restore and automatically save the window frame under a stable
   UTF-8 name (macOS user defaults; Windows HKCU\Software\Zant\<name>, binary
   WindowPlacement). Call immediately after creation, before app positioning,
   so the saved frame overrides the initial size/center. Off-screen Windows
   placements are ignored. NULL or "" disables saving without deleting data.
   Reapplying the same name leaves the current frame unchanged. */
void zant_window_set_autosave(ZantWindow *window, const char *name);
void zant_window_run(ZantWindow *window);
void zant_window_destroy(ZantWindow *window);
void zant_window_request_redraw(ZantWindow *window, int delay_ms);
/* Thread-safe: may be called from any thread. Asks the UI thread to call
   ZantHost.wake once (coalesced) and redraw; used by background work
   (PDF page rendering, decoding) to hand results to the UI. */
void zant_window_post_wake(ZantWindow *window);
void zant_window_set_cursor(ZantWindow *window, int cursor);
/* Window background colour (0xAARRGGBB); on Windows it also picks a light or
   dark system title bar. */
void zant_window_set_background(ZantWindow *window, uint32_t argb);
/* 1 when the system asks for less motion (macOS "Reduce motion", Windows
   "Animation effects" off). */
int zant_window_reduce_motion(void);
/* Unsaved-changes state (dot in the close button on macOS, "*" before the
   title on Windows). */
void zant_window_set_document_edited(ZantWindow *window, int edited);
const char *zant_window_renderer_name(ZantWindow *window);
void zant_window_schedule_snapshot(ZantWindow *window, const char *path, int delay_ms);
/* Window controls for app-drawn title bars. */
void zant_window_minimize(ZantWindow *window);
void zant_window_toggle_maximize(ZantWindow *window);
int zant_window_is_maximized(ZantWindow *window);
/* Asks to close (goes through ZANT_EVENT_WINDOW_CLOSE_REQUEST). */
void zant_window_close(ZantWindow *window);
/* 1 while the window is the active (key) window. */
int zant_window_is_active(ZantWindow *window);

/* Shown / hidden without closing (the window keeps its state). */
void zant_window_set_visible(ZantWindow *window, int visible);
int zant_window_is_visible(ZantWindow *window);
int zant_window_is_minimized(ZantWindow *window);
/* Shows the window, brings it to the front and gives it keyboard focus
   (activating the app, except for ZANT_WINDOW_PANEL on macOS). */
void zant_window_activate(ZantWindow *window);
/* Moves the window to a ZANT_PLACE_* spot, `margin` points from the edges;
   in a corner, `stack` more points are kept free next to the top / bottom
   edge it sits at (popups stacked in one corner). */
void zant_window_place(ZantWindow *window, int place, float margin, float stack);

/* ---- window properties after creation ----
   Sizes are of the content area in logical units (macOS points; Windows
   scales them by the window's DPI). */
/* The system title (title bar, Dock / taskbar, window menus); UTF-8. */
void zant_window_set_title(ZantWindow *window, const char *title);
/* Resizes the content area; the top-left corner stays put. Clamped to the
   minimum / maximum size. */
void zant_window_set_size(ZantWindow *window, float width, float height);
/* Resizes the content area keeping the ZANT_PLACE_* corner `anchor` where
   it is (ZANT_PLACE_TRAY_CORNER: the corner the tray is at; CENTER: the
   middle), in one move. Clamped like zant_window_set_size. */
void zant_window_resize_anchored(ZantWindow *window, float width, float height, int anchor);
/* The smallest / largest content size the user can resize to. A maximum of 0
   in a dimension leaves it unlimited. */
void zant_window_set_min_size(ZantWindow *window, float width, float height);
void zant_window_set_max_size(ZantWindow *window, float width, float height);
/* Above the other apps' windows (not for panels / overlays, which float). */
void zant_window_set_always_on_top(ZantWindow *window, int on);
/* Full screen: macOS in its own Space, Windows borderless over the monitor.
   Ignored for panels and overlays. */
void zant_window_set_fullscreen(ZantWindow *window, int on);
int zant_window_is_fullscreen(ZantWindow *window);

/* ---- screens, other apps' windows, screen capture ----
   Desktop units: macOS points, Windows physical pixels; global coordinates
   with the origin at the top left of the primary screen, y down.
   units_per_point converts desktop units to the logical points a window on
   that screen lays out in (1 on macOS, the screen's scale on Windows). */
typedef struct ZantScreenInfo {
    uint32_t id; /* CGDirectDisplayID / enumeration index; stable while connected */
    float x, y, width, height;                     /* full frame */
    float work_x, work_y, work_width, work_height; /* minus menu bar / Dock / taskbar */
    float scale;           /* pixels per logical point */
    float units_per_point; /* desktop units per logical point */
    int primary;
} ZantScreenInfo;
/* Connected screens (primary first on macOS); returns the count, writes at
   most `capacity`. */
int zant_screen_list(ZantScreenInfo *out, int capacity);

typedef struct ZantWindowInfo {
    float x, y, width, height; /* desktop units */
    uint32_t pid;
    char app[64]; /* owner name, UTF-8 (may be empty) */
} ZantWindowInfo;
/* Normal app windows that are on screen, front to back: no desktop, menu
   bar, Dock / taskbar or invisible / cloaked / minimized windows, none
   smaller than 40x40 points. Includes this app's own visible windows.
   Any thread. */
int zant_window_list(ZantWindowInfo *out, int capacity);

/* Screen recording permission: 1 granted (always on Windows), 0 not. */
int zant_screen_capture_access(void);
/* macOS: shows the system prompt the first time (later: nothing; the user
   enables it in System Settings). Once requested (remembered across
   launches), zant_screen_capture_access notices a grant without a restart.
   Returns zant_screen_capture_access(). */
int zant_screen_capture_request(void);
/* 1 once the app has requested access (the one-time system prompt is used
   up; always 1 on Windows). */
int zant_screen_capture_requested(void);
/* macOS: System Settings > Privacy & Security > Screen Recording. */
void zant_open_screen_capture_settings(void);

typedef struct ZantCapture {
    uint32_t screen_id;
    uint8_t *pixels; /* premultiplied 32-bit, zant_image_from_pixels order; free with zant_capture_free */
    int width, height, stride;
} ZantCapture;
/* Captures every screen at native resolution without the cursor, in the
   order of zant_screen_list. Blocks; call it from a background thread (never
   the UI thread on macOS). Returns the count; 0 on failure / no permission. */
int zant_screen_capture_all(ZantCapture *out, int capacity);
void zant_capture_free(uint8_t *pixels);

/* UI thread: sizes a ZANT_WINDOW_OVERLAY window to the full frame of screen
   `index` of zant_screen_list, shows it on top and gives it the keyboard.
   Hiding it hands the keyboard back to the previously active window. */
void zant_window_cover_screen(ZantWindow *window, int index);

/* Seconds east of UTC of the local time zone now (daylight saving included). */
int zant_local_utc_offset(void);

/* ---- text recognition (OCR) ----
   Byte positions are UTF-8 offsets into `text`, lines joined by '\n'.
   Rects are image pixels, top-left origin. */
typedef struct ZantOcrToken {
    uint32_t start, len;
    float x, y, width, height;
} ZantOcrToken;
typedef struct ZantOcrLine {
    uint32_t start, len;
    float x, y, width, height;
    uint32_t first_token, token_count;
} ZantOcrLine;
typedef struct ZantOcrResult {
    char *text;
    size_t text_len;
    ZantOcrLine *lines;
    size_t line_count;
    ZantOcrToken *tokens;
    size_t token_count;
} ZantOcrResult;
/* 1 when the system has a built-in recognizer (macOS Vision); 0 elsewhere. */
int zant_ocr_available(void);
/* Recognizes text in premultiplied 32-bit pixels (zant_image_from_pixels
   order). Blocks; any thread. NULL when unavailable or on failure. */
ZantOcrResult *zant_ocr_recognize(const uint8_t *pixels, int width, int height, int stride);
void zant_ocr_free(ZantOcrResult *result);

/* Ends the event loop (all windows close) without asking the app again. */
void zant_app_quit(void);
/* Single instance per user: returns 1 for the first process with this
   app id; a later one returns 0 after asking the first one to come forward
   (it gets ZANT_APP_EVENT_REOPEN) and should exit. Call before creating
   windows. */
int zant_app_single_instance(const char *app_id);
/* Launch at login, the system's own way: macOS SMAppService (the app's
   entry in System Settings > General > Login Items; packaged apps only),
   Windows the user's Run key (name: the app id; the app starts with
   --zant-login). get: 0 off, 1 on, 2 waiting for the user's approval
   (macOS; Windows: turned off in Task Manager / Settings > Startup). An
   entry that starts another copy of the app reads 0 on Windows. set: 1 done
   (macOS: maybe waiting for approval, read get), 0 failed, -1 not possible
   here (an unpackaged macOS build, macOS before 13). Windows: on also undoes
   a Task Manager "Disabled", off removes that record too. */
int zant_launch_at_login_get(const char *app_id);
int zant_launch_at_login_set(const char *app_id, int on);
/* 1 when set can work here (macOS: a packaged app on macOS 13+). */
int zant_launch_at_login_supported(void);
/* The system's list of apps that start at login: macOS Login Items,
   Windows Settings > Apps > Startup. */
void zant_open_login_item_settings(void);
/* 1 when the system opened this process at login. macOS knows it once
   the event loop runs (windows with hidden_at_login wait for it). */
int zant_app_launched_at_login(void);

/* App-level events, delivered on the UI thread. */
enum {
    ZANT_APP_EVENT_TRAY_CLICK = 1, /* Windows: left click on the tray icon */
    ZANT_APP_EVENT_TRAY_MENU = 2,  /* a tray / status bar menu item: id */
    ZANT_APP_EVENT_HOTKEY = 3,     /* a global hotkey: id */
    ZANT_APP_EVENT_REOPEN = 4,     /* macOS: Dock icon clicked (or app reopened) */
    ZANT_APP_EVENT_CLIPBOARD = 5,  /* the clipboard changed (zant_clipboard_watch) */
    ZANT_APP_EVENT_EXIT = 6,       /* the app is about to end (the process exits after it) */
};
typedef struct ZantAppEvent {
    int type;
    int id;
} ZantAppEvent;
void zant_app_set_handler(void (*handler)(void *userdata, const ZantAppEvent *event), void *userdata);

/* Tray icon (Windows notification area) / status bar item (macOS menu bar).
   rgba: straight-alpha RGBA, width × height pixels, `scale` pixels per
   point (macOS draws it `width / scale` points wide). rgba_light (Windows,
   may be NULL): the variant for a light taskbar; the icon follows the
   taskbar's light / dark mode. template_image (macOS): only alpha is used,
   tinted for the menu bar. Items make the menu
   (macOS: shown on click; Windows: on right click; a left click sends
   ZANT_APP_EVENT_TRAY_CLICK). Calling it again replaces icon and menu. */
typedef struct ZantTrayItem {
    const char *title; /* UTF-8; NULL or "" with separator */
    int id;
    int separator;
    int checked;
    int disabled;
} ZantTrayItem;
int zant_tray_set(const uint8_t *rgba, const uint8_t *rgba_light, int width, int height, float scale,
                  int template_image, const char *tooltip, const ZantTrayItem *items, int count);
/* Changes only the icon and tooltip of the tray icon zant_tray_set added
   (an open menu stays open); 0 when there is none. */
int zant_tray_set_icon(const uint8_t *rgba, const uint8_t *rgba_light, int width, int height, float scale,
                       int template_image, const char *tooltip);
void zant_tray_remove(void);
/* With a tray icon the app behaves like other tray / menu bar apps: on
   macOS its Dock icon and menu bar show only while one of its normal
   windows is open (or minimized), the standard switch between the regular
   and accessory activation policies; on Windows hidden windows have no
   taskbar button anyway. */
/* Pixel size of the tray icon on this display (Windows: the small icon
   size, 16 at 100%; macOS: 36, an 18 pt menu bar icon at @2x). */
int zant_tray_icon_pixels(void);

/* System-wide hotkey (works while other apps are frontmost): key is a
   ZANT_KEY_* or a lowercase ASCII letter / digit, modifiers ZANT_MOD_*
   (at least one of control / alt / meta). Returns 0 when the combination is
   taken by another app or not supported. */
int zant_hotkey_register(int id, int key, int modifiers);
void zant_hotkey_unregister(int id);

/* The computer's name as the user sees it (macOS: "Brian's MacBook Pro",
   Windows: the computer name), UTF-8, NUL-terminated; returns the bytes
   needed including the NUL (copies at most `capacity`). */
size_t zant_device_name(char *out, size_t capacity);

/* 1 when the system uses the dark appearance (macOS Dark Mode, Windows
   "Choose your app mode: Dark"). */
int zant_system_dark_mode(void);

int zant_clipboard_set_text(const char *text, size_t length);
/* Empties the clipboard (nothing to paste afterwards); 1 on success. */
int zant_clipboard_clear(void);
/* The image on the clipboard as PNG bytes (malloc'd; free with
   zant_clipboard_free), or NULL when it holds no image. macOS: PNG or TIFF;
   Windows: the "PNG" format or a bitmap (CF_DIBV5 / CF_DIB). */
uint8_t *zant_clipboard_get_image_png(size_t *out_len);
/* Puts a PNG image on the clipboard, in the formats other apps read
   (macOS: PNG + TIFF; Windows: "PNG" + CF_DIBV5). */
int zant_clipboard_set_image_png(const uint8_t *png, size_t len);
/* Files and folders on the clipboard (copied in Finder / Explorer): their
   paths, UTF-8, one per line (free with zant_clipboard_free), or NULL. */
char *zant_clipboard_get_files(size_t *out_len);
/* Puts files on the clipboard (paths one per line), to paste in Finder /
   Explorer like copied ones. */
int zant_clipboard_set_files(const char *paths, size_t len);
/* The user's Downloads folder (UTF-8); its length, 0 when unknown. */
size_t zant_downloads_dir(char *out, size_t capacity);
void zant_clipboard_free(void *bytes);

/* Changes each time anything (any app) writes to the clipboard. */
uint64_t zant_clipboard_change_count(void);
/* What the app that wrote the clipboard asks clipboard managers to do with
   it (password managers mark passwords this way): ZANT_CLIPBOARD_NO_HISTORY |
   ZANT_CLIPBOARD_NO_SYNC bits, 0 for ordinary content. macOS: the
   nspasteboard.org concealed / transient / auto-generated types (both bits).
   Windows: ExcludeClipboardContentFromMonitorProcessing or Clipboard Viewer
   Ignore (both), CanIncludeInClipboardHistory = 0 (both),
   CanUploadToCloudClipboard = 0 (no sync). */
enum {
    ZANT_CLIPBOARD_NO_HISTORY = 1,
    ZANT_CLIPBOARD_NO_SYNC = 2,
};
int zant_clipboard_privacy(void);
/* Sends ZANT_APP_EVENT_CLIPBOARD after each clipboard change, including
   this app's own writes (Windows: clipboard listener; macOS: the change
   count checked on the UI thread every 0.3 s). */
void zant_clipboard_watch(int enable);
/* Returns the number of UTF-8 bytes required, including the trailing NUL. When
 * out is non-NULL, copies up to capacity bytes including the NUL. */
size_t zant_clipboard_get_text(char *out, size_t capacity);

/* Native dialogs. Paths are UTF-8; free results with zant_dialog_free.
 * extensions: comma separated ("md,markdown,txt"); NULL or "" allows any. */
char *zant_open_file_dialog_ext(const char *extensions);
char *zant_save_file_dialog_ext(const char *default_name, const char *extensions);
void zant_dialog_free(char *value);
/* Returns 0 for the first button, 1 for the second, 2 for the third. */
int zant_confirm_dialog(const char *title, const char *message, const char *first,
                        const char *second, const char *third);
int zant_open_url(const char *url);
/* Shows a file or folder (UTF-8 path) selected in Finder / Explorer. */
int zant_reveal_path(const char *path);

#ifdef __cplusplus
}
#endif

#endif
