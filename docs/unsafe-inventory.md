# blik's `unsafe` inventory (T-294)

Last verified: 2026-11-14 (blik 0.6.101, after T-296)

Every `unsafe` block, function, impl and extern block in `crates/`, with the SAFETY note that
says what it relies on. Two checks keep it whole:
- **clippy's `undocumented_unsafe_blocks`** (workspace lints, Cargo.toml): a block or impl
  without a `// SAFETY:` comment directly above it is a warning, and both clippy runs stay at
  zero warnings.
- **`just unsafe-check`** (`scripts/unsafe-inventory.py --check`): the table below is written
  from the code. A site added, removed or given another note makes it stale until the row is
  read and the table written again (`python -I scripts/unsafe-inventory.py --write`). The table
  names no line numbers, so an edit above a site does not make it stale;
  `python -I scripts/unsafe-inventory.py` prints it with line numbers for reading the code.

## Where the `unsafe` is, and why
blik has no `unsafe` of its own for speed. Every site is a call into a C library or the
kernel that no safe crate wraps the way blik needs:
- **libmpv** (crates/blik/src/video.rs, video/ring.rs: 145 sites). libmpv is opened at the
  first video (`dlopen`, D-214), so every client and render call goes through a function
  pointer looked up by name. The 26 `unsafe fn` wrappers in `mod ffi` each call one pointer
  and carry libmpv's contract (client.h, render.h). The rest are the calls themselves, the
  event data read by its format, the GL calls on the window's context, and the software
  renderer of the grid's frames.
- **libarchive** (blik-core archive.rs: 19), opened at the first comic book (D-235), the same
  `dlopen` way.
- **libheif** (heif_tiles.rs: 15), the tile-by-tile decode of HEIF grids (D-216), which
  libheif-rs does not offer; since 0.6.134 also each worker context's memory budget, written
  into the limits libheif hands out after their version is checked (T-422).
- **libwebp** (webp.rs: 13; T-299 added `still_size`), the system library through blik's own mirrored structs (T-083).
- **libjpeg-turbo** (jpeg_turn.rs: 5), the cropped row decode for the byte-exact rotate undo
  (D-108); turbojpeg's safe crate has no cropping region.
- **The kernel and libc** (signals.rs, ipc.rs, tile_into.rs, video_tiles.rs, main.rs,
  fileops.rs, organize.rs, xmp.rs: 21): the signal pipe, the socket's umask, `setsid` before
  `exec`, `pidfd_open` / `poll`, `mallopt`, `getuid`, `localtime_r`, a test's `mkfifo`.

## The review, 2026-11-14
Each note was read against its code. The sites where a file blik opens sets the sizes got a
closer read, because a hostile file reaches them:
- **heif_tiles.rs `Tile::paste`:** the slice over libheif's plane covers
  `stride * (rows - 1) + cols * 4` bytes. It is checked first that the stride is at least
  `tw * 4`, that the tile is at least `cols x rows`, and that neither is 0, so the slice stays
  inside the plane's `th` rows. Sound.
- **archive.rs `data`:** libarchive writes at most the buffer's length. A larger count would
  make `buf[..n]` panic, not read past the buffer, and the total is capped (`too_big`). Sound.
- **jpeg_turn.rs `rows`:** `out` must be exactly `w * rows * 4` bytes, and the region is
  `rows` rows of the full width at that pitch. libjpeg-turbo refuses a region outside the
  picture. The doc of the crop had said the opposite of the real behaviour (S9, journal 0031);
  the note follows the measured behaviour, and the unit tests pin it. Sound.
- **webp.rs:** the mirrored structs follow `<webp/decode.h>` of decoder ABI 0x0210. libwebp
  checks that version in both `Internal` calls and refuses a mismatch, so a changed system
  library fails loudly instead of writing a wrong layout. Each encoder buffer is copied out
  before libwebp's own free, once. Sound.
- **video.rs, the software renderer (`ThumbCore::render`):** the buffer is
  `stride * hgt + 64` bytes, and the frame starts at a 64-byte boundary `off` bytes in. The
  note needs `off < 64`. **Fixed in this review:** `off` came from `align_offset(64)`, which
  std allows to return `usize::MAX` ("Only your algorithm's performance can depend on getting
  a usable offset here, not its correctness"). It never does that for a `u8` pointer at run
  time, but the note did not hold by std's contract. `off` is now computed from the address.
- **video.rs, the event data and nodes:** a `PROPERTY_CHANGE` event's data is read only under
  the format libmpv gives with it, and a node's union only under its own format. The lists'
  slices are made only for a non-null pointer and a count above 0. `node_json` recurses over
  nodes libmpv made, never over a client's JSON (blik parses that itself). Sound.
- **video.rs, `Handle`'s `Send` / `Sync`:** libmpv's client API may be called from any thread
  (client.h, "Threading"). The one call that may not, `mpv_wait_event`, runs only on the
  core's event thread (`blik-mpv-events`); the grid's `ThumbCore` waits on its own handle, on
  its own thread. Sound.
- **The libmpv wrappers:** each `unsafe fn` in `mod ffi` calls a pointer looked up in
  libmpv.so.2 with the type client.h / render.h give it. A major ABI change would come as
  libmpv.so.3, which blik does not open. Sound.
- **signals.rs:** the handler only writes one byte to a non-blocking pipe (`write(2)` is
  async-signal-safe). **tile_into.rs:** only `setsid` runs between `fork` and `exec`. Sound.

Not covered here: the C libraries' own bugs. A hostile file can still crash or exploit
libheif, libwebp, libjxl, libjpeg-turbo, libarchive or libmpv's decoders inside blik's
process. Those come from Arch's packages and their own advisories (journal 0344). The fuzz
targets (T-295) run these libraries through blik's own wrappers.

## The table

<!-- generated by scripts/unsafe-inventory.py: begin -->
419 sites in code (3 without a SAFETY note found by this scan; clippy's undocumented_unsafe_blocks is the strict check), 61 function-pointer types not counted.

| file | kind | in | SAFETY note |
|---|---|---|---|
| crates/blik/src/app/args.rs | block | `pin_malloc_mmap_threshold` | mallopt only sets an allocator parameter; called first thing in main, before any thread. |
| crates/blik/src/app/args.rs | block | `raise_open_files` | getrlimit writes only the struct we own; called first thing in main, before any thread |
| crates/blik/src/app/args.rs | block | `raise_open_files` | setrlimit reads only the struct we own; a soft limit at most the hard one |
| crates/blik/src/app/args.rs | block | `open_files` | getrlimit writes only the struct we own |
| crates/blik/src/app/start.rs | block | `video_setup` | a plain string query on eframe's current context |
| crates/blik/src/app/start.rs | block | `new` | a plain string query on eframe's current context |
| crates/blik/src/app/start.rs | block | `new` | a plain integer query on eframe's current context |
| crates/blik/src/ipc.rs | block | `bind` | umask only swaps the process's file-creation mask, put back at once; with 077 a file or folder another thread creates meanwhile is still its owner'... |
| crates/blik/src/ipc.rs | block | `bind` | as above; the mask the swap returned goes back |
| crates/blik/src/mac.rs | block | `install` | the class is alive as long as the process; the function is called with the arguments the type string names (an unsigned word back, the object, the ... |
| crates/blik/src/mac.rs | fn | `may_quit` | (no note) |
| crates/blik/src/signals.rs | block | `on_signal` | write(2) on a valid fd from a stack byte is async-signal-safe; the write end is non-blocking, so a full pipe drops the byte instead of hanging the ... |
| crates/blik/src/signals.rs | block | `install` | pipe2 fills the two-element array it is given. |
| crates/blik/src/signals.rs | block | `install` | pipe fills the two-element array it is given; fcntl on the fds it just made. |
| crates/blik/src/signals.rs | block | `install` | fcntl on the fd just made. |
| crates/blik/src/signals.rs | block | `install` | the read end is ours alone from here on; File closes it if the thread ends. |
| crates/blik/src/signals.rs | block | `install` | a zeroed sigaction is a valid start; the handler is a plain extern "C" fn that only writes to the pipe. |
| crates/blik/src/signals.rs | block | `to_dev_null` | dup2 onto the standard fds from a file we hold open for the call. |
| crates/blik/src/signals.rs | block | `a_sigterm_reaches_the_window_as_a_pending_signal` | raise(2) to this test process, whose handler only writes to the pipe. |
| crates/blik/src/signals.rs | block | `a_sigterm_reaches_the_window_as_a_pending_signal` | signal(2) back to the default action. |
| crates/blik/src/tile_into.rs | block | `start_window` | only setsid runs between fork and exec; its failure comes back as the spawn's error. |
| crates/blik/src/video/calls.rs | block | `command_async_id` | valid handle; a NULL-terminated array of NUL-terminated strings, which libmpv copies before it returns |
| crates/blik/src/video/calls.rs | block | `run_load` | valid handle; a NULL-terminated array of NUL-terminated strings alive through the call; libmpv fills the node on success |
| crates/blik/src/video/calls.rs | block | `run_load` | filled by libmpv above (r >= 0), read before it is freed, freed once |
| crates/blik/src/video/calls.rs | block | `command` | valid handle; a NULL-terminated array of NUL-terminated strings alive through the call |
| crates/blik/src/video/calls.rs | block | `next_frame_flags` | a live render context; `info` outlives the call |
| crates/blik/src/video/calls.rs | block | `set` | valid handle, NUL-terminated strings |
| crates/blik/src/video/calls.rs | block | `get_name` | valid handle; the returned string is ours to free |
| crates/blik/src/video/calls.rs | block | `get_name` | a non-null answer is a NUL-terminated string that lives until mpv_free |
| crates/blik/src/video/calls.rs | block | `get_name` | libmpv's own allocation, freed once, not read after (copied into `s` above) |
| crates/blik/src/video/calls.rs | block | `get_json` | valid handle; libmpv fills the node on success and we free it once below |
| crates/blik/src/video/calls.rs | block | `get_json` | filled by libmpv above (r >= 0) |
| crates/blik/src/video/calls.rs | block | `get_json` | a node libmpv made, read before it is freed |
| crates/blik/src/video/calls.rs | block | `get_json` | freed once, by the library that made it |
| crates/blik/src/video/calls.rs | fn | `node_json` | `node` is a node libmpv returned and has not freed yet. |
| crates/blik/src/video/calls.rs | block | `node_json` | a NUL-terminated string inside the node |
| crates/blik/src/video/calls.rs | block | `node_json` | each union field is read only under its format |
| crates/blik/src/video/close.rs | block | `close` | the render context is ours; freed once |
| crates/blik/src/video/close.rs | block | `close` | the event thread is gone, and `close` was the window's last use of the handle: nothing else uses it |
| crates/blik/src/video/ffi.rs | block | `sym` | T is the function pointer type client.h / render.h give this symbol (the fields above) |
| crates/blik/src/video/ffi.rs | fn | `mpv_create` | the caller keeps libmpv's contract for `mpv_create` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_create` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_initialize` | the caller keeps libmpv's contract for `mpv_initialize` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_initialize` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_terminate_destroy` | the caller keeps libmpv's contract for `mpv_terminate_destroy` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_terminate_destroy` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_set_option_string` | the caller keeps libmpv's contract for `mpv_set_option_string` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_set_option_string` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_get_property` | the caller keeps libmpv's contract for `mpv_get_property` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_get_property` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_free_node_contents` | the caller keeps libmpv's contract for `mpv_free_node_contents` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_free_node_contents` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_set_property_string` | the caller keeps libmpv's contract for `mpv_set_property_string` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_set_property_string` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_command` | the caller keeps libmpv's contract for `mpv_command` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_command` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_command_ret` | the caller keeps libmpv's contract for `mpv_command_ret` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_command_ret` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_command_async` | the caller keeps libmpv's contract for `mpv_command_async` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_command_async` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_get_property_string` | the caller keeps libmpv's contract for `mpv_get_property_string` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_get_property_string` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_get_property_osd_string` | the caller keeps libmpv's contract for `mpv_get_property_osd_string` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_get_property_osd_string` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_free` | the caller keeps libmpv's contract for `mpv_free` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_free` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_observe_property` | the caller keeps libmpv's contract for `mpv_observe_property` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_observe_property` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_hook_add` | the caller keeps libmpv's contract for `mpv_hook_add` (client.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_hook_add` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_hook_continue` | the caller keeps libmpv's contract for `mpv_hook_continue` (client.h): once for each event. |
| crates/blik/src/video/ffi.rs | block | `mpv_hook_continue` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_request_log_messages` | the caller keeps libmpv's contract for `mpv_request_log_messages` (client.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_request_log_messages` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_wait_event` | the caller keeps libmpv's contract for `mpv_wait_event` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_wait_event` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_error_string` | the caller keeps libmpv's contract for `mpv_error_string` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_error_string` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_create` | the caller keeps libmpv's contract for `mpv_render_context_create` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_create` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_set_update_callback` | the caller keeps libmpv's contract for `mpv_render_context_set_update_callback` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_set_update_callback` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_update` | the caller keeps libmpv's contract for `mpv_render_context_update` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_update` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_render` | the caller keeps libmpv's contract for `mpv_render_context_render` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_render` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_report_swap` | the caller keeps libmpv's contract for `mpv_render_context_report_swap` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_report_swap` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_get_info` | the caller keeps libmpv's contract for `mpv_render_context_get_info` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_get_info` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/ffi.rs | fn | `mpv_render_context_free` | the caller keeps libmpv's contract for `mpv_render_context_free` (client.h, render.h). |
| crates/blik/src/video/ffi.rs | block | `mpv_render_context_free` | the caller keeps libmpv's contract; the pointer is libmpv.so.2's own symbol |
| crates/blik/src/video/layer_mac.rs | block | `by_signal` | the context is retained; the parameter takes one number, read during the call. By hand, since the bindings want one more package for it |
| crates/blik/src/video/layer_mac.rs | block | `draw` | valid render context: the layer goes before it (`begin_close`) |
| crates/blik/src/video/layer_mac.rs | block | `draw` | back to the window's own framebuffer; the draw goes to the GPU before the layer shows the buffer; a valid render context, told of the picture shown |
| crates/blik/src/video/layer_mac.rs | block | `draw` | an IOSurface is one of the things a layer shows |
| crates/blik/src/video/layer_mac.rs | block | `place` | the window keeps its frame view, and it is retained here |
| crates/blik/src/video/layer_mac.rs | block | `place` | as above |
| crates/blik/src/video/layer_mac.rs | block | `buffer` | constants of the system's frameworks |
| crates/blik/src/video/layer_mac.rs | block | `buffer` | the keys and numbers IOSurface names |
| crates/blik/src/video/layer_mac.rs | block | `buffer` | a colour space's property list is what this key takes |
| crates/blik/src/video/layer_mac.rs | block | `buffer` | objects of our own on the current context; the texture keeps the surface |
| crates/blik/src/video/layer_mac.rs | block | `drop_ring` | objects of our own on the current context |
| crates/blik/src/video/layer_mac.rs | block | `at_once` | NSObject asks nothing of its subclasses; `Beat` has no Drop |
| crates/blik/src/video/layer_mac.rs | impl | `at_once` | NSObjectProtocol has no safety requirements |
| crates/blik/src/video/layer_mac.rs | block | `at_once` | the signature of a display link's selector |
| crates/blik/src/video/layer_mac.rs | block | `new` | a constant of the system's framework |
| crates/blik/src/video/layer_mac.rs | block | `new` | the name of a constant that is a string for good, or null |
| crates/blik/src/video/layer_mac.rs | block | `new` | NSObject's own init |
| crates/blik/src/video/layer_mac.rs | block | `new` | `beat:` takes the link; the main thread's run loop, on the main thread |
| crates/blik/src/video/mirror.rs | fn | `store` | `prop` is the event's property, its data valid for its format until the next mpv_wait_event. |
| crates/blik/src/video/mirror.rs | block | `store` | a FLAG's data points at an int |
| crates/blik/src/video/mirror.rs | block | `store` | an INT64's data points at an int64 |
| crates/blik/src/video/mirror.rs | block | `store` | a FLAG's data points at an int |
| crates/blik/src/video/mirror.rs | block | `store` | a DOUBLE's data points at a double |
| crates/blik/src/video/render.rs | fn | `on_update` | `data` is the leaked `Wake` given to `mpv_render_context_set_update_callback`; it lives for the process. |
| crates/blik/src/video/render.rs | block | `on_update` | `data` is the leaked `Wake` (this fn's contract above), never freed, only read |
| crates/blik/src/video/render.rs | fn | `get_proc` | libmpv's `get_proc_address` callback: `ctx` is the `ProcFn` `Video::new` passed in `mpv_opengl_init_params`, `name` a NUL-terminated GL function na... |
| crates/blik/src/video/render.rs | block | `get_proc` | `ctx` points at the `ProcFn` on `Video::new`'s stack, alive through the create call |
| crates/blik/src/video/render.rs | block | `get_proc` | libmpv passes a NUL-terminated name that lives through this call (render_gl.h) |
| crates/blik/src/video/render.rs | block | `retire` | our own framebuffer and texture on the current context |
| crates/blik/src/video/render.rs | block | `standard_state` | two switches of the current context |
| crates/blik/src/video/render.rs | block | `draw_into` | the caller's valid render context, params alive through the call |
| crates/blik/src/video/render.rs | block | `clear_black` | our own framebuffer on the current context; the scissor test is put back as found |
| crates/blik/src/video/render.rs | block | `take_undrawn` | valid render context |
| crates/blik/src/video/render.rs | block | `take_undrawn` | valid render context; as `frame`, each render call follows a reported swap |
| crates/blik/src/video/render.rs | block | `take_undrawn` | valid render context, params alive through the call |
| crates/blik/src/video/render.rs | block | `frame` | valid render context; tells libmpv a frame was presented (its timing) |
| crates/blik/src/video/render.rs | block | `frame` | valid render context |
| crates/blik/src/video/render.rs | block | `frame` | back to eframe's own framebuffer |
| crates/blik/src/video/render.rs | block | `read_lit` | a state query on the current context |
| crates/blik/src/video/render.rs | block | `read_lit` | a state query on the current context |
| crates/blik/src/video/render.rs | block | `read_lit` | our own framebuffer on the current context; `row` holds one row of RGBA8 |
| crates/blik/src/video/render.rs | block | `read_lit` | a state query on the current context |
| crates/blik/src/video/render.rs | block | `target` | our own texture on the current context |
| crates/blik/src/video/render.rs | block | `target` | plain object creation on the current context |
| crates/blik/src/video/ring.rs | block | `free` | our own objects on the current context, deleted once |
| crates/blik/src/video/ring.rs | block | `make_slot` | plain object creation on the current context |
| crates/blik/src/video/ring.rs | block | `blit` | our own framebuffers on the current context; the scissor test (which clips a blit) is put back as found, and eframe's own framebuffer bound again |
| crates/blik/src/video/setup.rs | block | `new` | valid handle, a NUL-terminated name |
| crates/blik/src/video/setup.rs | block | `new` | `wake` lives for the process |
| crates/blik/src/video/setup.rs | block | `start` | plain constructor; null on failure |
| crates/blik/src/video/setup.rs | block | `start` | valid handle, NUL-terminated strings |
| crates/blik/src/video/setup.rs | block | `start` | the handle is ours and not yet shared |
| crates/blik/src/video/setup.rs | block | `start` | valid handle; reads the config in dir (if any) |
| crates/blik/src/video/setup.rs | block | `start` | the handle mpv_create gave, no render context on it yet, not used after this |
| crates/blik/src/video/setup.rs | block | `renderer` | valid handle and params; `gpa` outlives the call (libmpv loads its GL functions here) |
| crates/blik/src/video/setup.rs | block | `watch` | valid handle, a NUL-terminated name |
| crates/blik/src/video/setup.rs | block | `watch` | valid handle, a NUL-terminated name |
| crates/blik/src/video/setup.rs | block | `watch` | valid handle, a NUL-terminated name |
| crates/blik/src/video/setup.rs | block | `watch` | valid handle, a NUL-terminated level name |
| crates/blik/src/video/setup.rs | block | `quit_and_destroy` | no event thread exists yet; the handle is destroyed once, after its start failed, and the window no longer uses it |
| crates/blik/src/video/setup.rs | block | `nodes_come_back_in_mpv_ipc_json` | every pointer above lives to the end of the test |
| crates/blik/src/video/stills.rs | block | `with_options` | plain constructor; null on failure |
| crates/blik/src/video/stills.rs | block | `with_options` | valid handle, NUL-terminated strings |
| crates/blik/src/video/stills.rs | block | `with_options` | the handle mpv_create gave, no render context on it yet, not used after this |
| crates/blik/src/video/stills.rs | block | `with_options` | valid handle, options set |
| crates/blik/src/video/stills.rs | block | `with_options` | the handle mpv_create gave, no render context on it yet, not used after this |
| crates/blik/src/video/stills.rs | block | `with_options` | valid handle; the params array ends with PARAM_INVALID and outlives the call |
| crates/blik/src/video/stills.rs | block | `with_options` | the handle mpv_create gave, no render context on it yet, not used after this |
| crates/blik/src/video/stills.rs | block | `with_options` | valid handle, a static NUL-terminated name |
| crates/blik/src/video/stills.rs | block | `load` | valid handle; a NULL-terminated array of strings alive through the call |
| crates/blik/src/video/stills.rs | block | `take_frame` | valid handle; only this thread waits on it; the event lives until the next wait |
| crates/blik/src/video/stills.rs | block | `take_frame` | a PROPERTY_CHANGE event's data is an mpv_event_property |
| crates/blik/src/video/stills.rs | block | `take_frame` | checked above |
| crates/blik/src/video/stills.rs | block | `take_frame` | the render context is ours; flip_page's second wait is for this report |
| crates/blik/src/video/stills.rs | block | `wait_duration` | valid handle; only this thread waits on it; the event lives until the next wait |
| crates/blik/src/video/stills.rs | block | `wait_duration` | a PROPERTY_CHANGE event's data is an mpv_event_property |
| crates/blik/src/video/stills.rs | block | `wait_duration` | checked above |
| crates/blik/src/video/stills.rs | block | `has_frame` | the render context is ours; called on its own thread |
| crates/blik/src/video/stills.rs | block | `take_pending` | the render context is ours |
| crates/blik/src/video/stills.rs | block | `render` | off < 64 and the buffer holds stride * hgt bytes past it |
| crates/blik/src/video/stills.rs | block | `render` | every pointer in rp is alive through the call; the buffer fits size x stride |
| crates/blik/src/video/stills.rs | block | `drop` | the render context goes before its core (render.h); both are ours |
| crates/blik/src/video/threads.rs | block | `listen` | the only thread that waits on this handle |
| crates/blik/src/video/threads.rs | block | `event` | a START_FILE event's data is an mpv_event_start_file |
| crates/blik/src/video/threads.rs | block | `event` | an END_FILE event's data is an mpv_event_end_file |
| crates/blik/src/video/threads.rs | block | `event` | a LOG_MESSAGE event's data is an mpv_event_log_message whose NUL-terminated strings stay valid until the next mpv_wait_event |
| crates/blik/src/video/threads.rs | block | `event` | a HOOK event's data is an mpv_event_hook; its hook goes on once, here |
| crates/blik/src/video/threads.rs | block | `event` | a PROPERTY_CHANGE event's data is an mpv_event_property |
| crates/blik/src/video/threads.rs | block | `property` | the format says what the data points at (NONE: unavailable) |
| crates/blik/src/video/threads.rs | block | `property` | valid handle; the event's name is NUL-terminated and valid until the next mpv_wait_event |
| crates/blik/src/video/threads.rs | block | `property` | libmpv's NUL-terminated string, ours to free |
| crates/blik/src/video/threads.rs | block | `property` | allocated by libmpv for this call |
| crates/blik/src/video/threads.rs | block | `property` | a NODE's data points at an mpv_node, valid until the next mpv_wait_event |
| crates/blik/src/video/threads.rs | block | `property` | a DOUBLE's data points at a double |
| crates/blik/src/video/threads.rs | block | `property` | a FLAG's data points at an int |
| crates/blik/src/video/threads.rs | block | `make_calls` | valid handle, a NUL-terminated name |
| crates/blik/src/video.rs | block | `err` | mpv_error_string returns a static string for any code |
| crates/blik/src/video.rs | impl | `by_processor` | libmpv's client API may be called from any thread (client.h, "Threading") |
| crates/blik/src/video.rs | impl | `by_processor` | as above; `mpv_wait_event`, the one call that is not, runs only on the event thread |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | kqueue has no arguments and returns a new fd or -1 |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | the fd is new and nobody else's |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | one live event to add, none to take, no timeout given |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | getppid has no arguments and cannot fail |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | none to add, room for one event, no timeout: the helper's end is the event |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | pidfd_open takes a pid and flags and returns a new close-on-exec fd or -1 |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | getppid has no arguments and cannot fail |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | one valid pollfd for the call; no timeout, the helper's end makes it readable |
| crates/blik/src/video_tiles.rs | block | `watch_until_gone` | our own fd, closed once |
| crates/blik/src/wide_colour.rs | block | `new` | winit's wl_display, alive as long as its event loop; this backend never closes it, and eframe drops App, which holds it, while the loop still runs ... |
| crates/blik/src/wide_colour.rs | block | `new` | winit's wl_surface of this window, alive as long as it |
| crates/blik/src/wide_colour_mac.rs | block | `new` | winit's live view, retained from here on; eframe calls this on the main thread |
| crates/blik-core/src/archive.rs | block | `sym` | T is the function pointer type archive.h / archive_entry.h give this symbol |
| crates/blik-core/src/archive.rs | block | `set` | a NUL-terminated name; a null base makes the other categories "C". Kept for the life of the process (one object, shared read-only by every thread). |
| crates/blik-core/src/archive.rs | block | `set` | a live locale object from newlocale (never freed) |
| crates/blik-core/src/archive.rs | block | `drop` | the locale this thread had before `set` (LC_GLOBAL_LOCALE or a live object) |
| crates/blik-core/src/archive.rs | fn | `read_input` | (all three): libarchive hands back `data` as it was set, the `Input` of the reader it runs for, and runs one callback at a time while the reader it... |
| crates/blik-core/src/archive.rs | block | `read_input` | see above |
| crates/blik-core/src/archive.rs | block | `read_input` | libarchive's own out pointer; the buffer stays as it is until the next call |
| crates/blik-core/src/archive.rs | fn | `skip_input` | (no note) |
| crates/blik-core/src/archive.rs | block | `skip_input` | see above |
| crates/blik-core/src/archive.rs | fn | `seek_input` | (no note) |
| crates/blik-core/src/archive.rs | block | `seek_input` | see above |
| crates/blik-core/src/archive.rs | block | `start` | the reader this one had is freed once; `input` is this reader's own, and no libarchive reader is left that would use it |
| crates/blik-core/src/archive.rs | block | `start` | a live reader; functions with the types of archive.h's callbacks, and `input`, which outlives it |
| crates/blik-core/src/archive.rs | block | `late` | this reader's own, and libarchive does not run now |
| crates/blik-core/src/archive.rs | block | `error` | a live reader; the text is NUL-terminated and lives until the next call |
| crates/blik-core/src/archive.rs | block | `error` | non-null, NUL-terminated (above) |
| crates/blik-core/src/archive.rs | block | `next` | a live reader and an out pointer for the entry it owns |
| crates/blik-core/src/archive.rs | block | `block` | a live reader and a buffer of buf.len() writable bytes |
| crates/blik-core/src/archive.rs | block | `read_name` | a live entry of this reader; the texts are NUL-terminated and owned by it |
| crates/blik-core/src/archive.rs | block | `wide_name` | a live entry of this reader; the text ends in a zero and is owned by it |
| crates/blik-core/src/archive.rs | block | `is_file` | a live entry of this reader |
| crates/blik-core/src/archive.rs | block | `is_encrypted` | a live entry of this reader |
| crates/blik-core/src/archive.rs | block | `size` | a live entry of this reader |
| crates/blik-core/src/archive.rs | block | `drop` | a reader freed once (null when there is none), then what it read from, made by `Box::into_raw` |
| crates/blik-core/src/archive.rs | block | `a_pass_through_a_book_ends_when_its_time_is_over` | the reader's own, and libarchive does not run now |
| crates/blik-core/src/events.rs | block | `cpu_ticks` | a struct of plain numbers, for which zeros are a value |
| crates/blik-core/src/events.rs | block | `cpu_ticks` | a live struct, which the call fills |
| crates/blik-core/src/events.rs | block | `clock_ticks` | sysconf has no preconditions |
| crates/blik-core/src/events.rs | block | `rss_mb` | sysconf has no preconditions |
| crates/blik-core/src/fileops.rs | block | `trash_places` | getuid has no preconditions and cannot fail |
| crates/blik-core/src/fileops.rs | block | `rename_if_free` | both paths are NUL-terminated and live through the call, which keeps neither |
| crates/blik-core/src/fileops.rs | block | `rename_if_free` | both paths are NUL-terminated and live through the call, which keeps neither |
| crates/blik-core/src/fileops.rs | block | `a_drive_s_trash_is_the_user_s_own` | getuid has no preconditions and cannot fail |
| crates/blik-core/src/heif_tiles.rs | block | `check` | libheif's error text is a NUL-terminated static string |
| crates/blik-core/src/heif_tiles.rs | block | `new` | a fresh context; libheif reads `bytes` without copying, and `Opened` borrows them for its whole life ('a), so they outlive the context |
| crates/blik-core/src/heif_tiles.rs | block | `new` | a live context and a pointer / length of live bytes |
| crates/blik-core/src/heif_tiles.rs | block | `new` | a context that read the file; the handle is released in Drop |
| crates/blik-core/src/heif_tiles.rs | block | `budget` | a live context; libheif hands out the context's own limits for the caller to change |
| crates/blik-core/src/heif_tiles.rs | block | `budget` | a non-null pointer to the context's limits, alive with the context |
| crates/blik-core/src/heif_tiles.rs | block | `bytes_a_pixel` | a live handle, and two numbers libheif writes |
| crates/blik-core/src/heif_tiles.rs | block | `tiling` | a live handle and context |
| crates/blik-core/src/heif_tiles.rs | block | `tiling` | a live handle and a version-1 struct to fill |
| crates/blik-core/src/heif_tiles.rs | block | `decode_tile` | a live handle; libheif allocates the tile's picture, which `Tile` releases |
| crates/blik-core/src/heif_tiles.rs | block | `open_whole` | a live handle |
| crates/blik-core/src/heif_tiles.rs | block | `whole_in` | a live handle; libheif allocates the picture, which `Tile` releases |
| crates/blik-core/src/heif_tiles.rs | block | `decode_whole` | libheif's plane holds `height` rows of `stride` bytes, and `plane` checked that a row fits its stride; it stays valid until `image` is dropped |
| crates/blik-core/src/heif_tiles.rs | block | `drop` | the picture libheif gave `decode_tile` or `decode_whole`, released once |
| crates/blik-core/src/heif_tiles.rs | block | `plane` | a live decoded picture; the plane stays valid until the picture is released |
| crates/blik-core/src/heif_tiles.rs | block | `plane` | as above |
| crates/blik-core/src/heif_tiles.rs | block | `paste` | libheif's plane holds `th` rows of `stride` bytes (stride >= tw * 4); the slice covers the first `rows` rows up to `cols * 4` bytes in the last, al... |
| crates/blik-core/src/heif_tiles.rs | block | `drop` | release what `new` took, each once; a null handle (a failed read) is skipped |
| crates/blik-core/src/heif_tiles.rs | block | `a_workers_context_holds_its_tiles_to_its_share` | the live context's own limits |
| crates/blik-core/src/heif_tiles.rs | block | `a_deep_picture_gets_the_memory_it_takes` | the live context's own limits |
| crates/blik-core/src/heif_tiles.rs | block | `a_whole_picture_has_a_memory_budget` | the live context's own limits |
| crates/blik-core/src/jxl.rs | block | `open` | the module exports ENTRY as abi::EntryFn (crates/blik-jxl, one build with this binary) |
| crates/blik-core/src/jxl.rs | block | `open` | the module's own entry point; it returns a static vtable or null |
| crates/blik-core/src/jxl.rs | block | `open` | non-null and static inside a module that is never closed |
| crates/blik-core/src/jxl.rs | block | `take` | the module filled `buf` with a live allocation of `len` bytes |
| crates/blik-core/src/jxl.rs | block | `take` | a `Buf` the module filled (or EMPTY), given back once |
| crates/blik-core/src/jxl.rs | fn | `alloc_rgba` | `ctx` is the `Out` that `decode` passes with this function, alive for the module's call. |
| crates/blik-core/src/jxl.rs | block | `alloc_rgba` | `ctx` is the `Out` `decode` passes for this call, alive and not otherwise borrowed |
| crates/blik-core/src/jxl.rs | block | `decode` | `bytes` is live for the call; `out`, `size` and `msg` are live locals the module writes only through the ABI's promises; `alloc_rgba` takes `out` a... |
| crates/blik-core/src/jxl.rs | block | `profile` | `bytes` live for the call, `out` a live local |
| crates/blik-core/src/jxl.rs | block | `restore` | `bytes` live for the call, `out` and `msg` live locals |
| crates/blik-core/src/jxl.rs | block | `libjxl_stops_at_its_budget` | as in `restore` |
| crates/blik-core/src/jxl.rs | block | `libjxl_stops_at_its_budget` | as above |
| crates/blik-core/src/jxl.rs | block | `libjxl_stops_at_its_budget` | as in `decode` |
| crates/blik-core/src/link.rs | block | `SHOpenFolderAndSelectItems` | COM is started for this thread, which ends with the process; the text ends in a zero and lives through the call; the item is freed once and not use... |
| crates/blik-core/src/link.rs | block | `set` | all three texts end in a zero and live through the call; the length is the data's, its zero too |
| crates/blik-core/src/link.rs | block | `number` | both texts end in a zero; the number has the four bytes the call is told |
| crates/blik-core/src/link.rs | block | `command` | both texts end in a zero; `bytes` holds the room of `data`, and says how much of it was written |
| crates/blik-core/src/link.rs | block | `off` | the text ends in a zero and lives through the call |
| crates/blik-core/src/module.rs | block | `open` | a NUL-terminated name that lives for the call |
| crates/blik-core/src/module.rs | block | `open` | a zero-terminated path that lives for the call; the second argument must be null |
| crates/blik-core/src/module.rs | fn | `function` | `T` is the function pointer type the library gives that name. |
| crates/blik-core/src/module.rs | block | `function` | an open library and a NUL-terminated name |
| crates/blik-core/src/module.rs | block | `function` | an open library and a NUL-terminated name |
| crates/blik-core/src/module.rs | block | `function` | the caller says that this is T; the size was looked at above |
| crates/blik-core/src/module.rs | block | `why` | the text is NUL-terminated and valid until this thread asks the loader again |
| crates/blik-core/src/module.rs | block | `why` | not null, NUL-terminated (above) |
| crates/blik-core/src/module.rs | block | `a_library_opens_and_gives_its_function` | getpid takes nothing and returns the pid, an int |
| crates/blik-core/src/module.rs | block | `a_library_opens_and_gives_its_function` | getpid has no arguments and cannot fail |
| crates/blik-core/src/module.rs | block | `a_library_opens_and_gives_its_function` | never called: there is no such function |
| crates/blik-core/src/organize.rs | block | `local_time` | `tm` is a plain C struct that localtime_r fully writes on success; both pointers are to live locals; localtime_r is the thread-safe variant (no sha... |
| crates/blik-core/src/os.rs | block | `group_in` | getegid has no preconditions and cannot fail |
| crates/blik-core/src/os.rs | block | `writes_like` | only umask runs between fork and exec, which is safe there and cannot fail |
| crates/blik-core/src/os.rs | block | `is_mount` | a struct of plain numbers, for which zeros are a value |
| crates/blik-core/src/os.rs | block | `is_mount` | a live C string and a live struct, which the call fills |
| crates/blik-core/src/os.rs | block | `mounts` | with no buffer it only counts |
| crates/blik-core/src/os.rs | block | `mounts` | a buffer of `size` bytes; it fills whole structs and says how many |
| crates/blik-core/src/os.rs | block | `mounts` | the kernel ends the name with a NUL inside its field |
| crates/blik-core/src/os.rs | block | `on_this_mac` | a struct of plain numbers and letters, for which zeros are a value |
| crates/blik-core/src/os.rs | block | `on_this_mac` | a live C string and a live struct, which the call fills |
| crates/blik-core/src/os.rs | block | `footprint` | a struct of plain numbers, for which zeros are a value |
| crates/blik-core/src/os.rs | block | `footprint` | getpid cannot fail; the struct is the one RUSAGE_INFO_V0 names, and the call fills it |
| crates/blik-core/src/os.rs | block | `sync` | the descriptor of a live file |
| crates/blik-core/src/os.rs | block | `memory` | a NUL-terminated name, and a number of `len` bytes that the call fills; nothing is set |
| crates/blik-core/src/os.rs | block | `hide_argument` | the kernel names the bytes of this process's own arguments, writable memory that lives as long as the process; std copies out of them only while `a... |
| crates/blik-core/src/os.rs | block | `run_dir_below` | geteuid has no preconditions and cannot fail |
| crates/blik-core/src/os.rs | block | `GetLogicalDrives` | GetLogicalDrives takes nothing and returns a bit per letter, 0 on an error |
| crates/blik-core/src/os.rs | block | `AttachConsole` | AttachConsole takes a number; a failure means there is no terminal to join and changes nothing |
| crates/blik-core/src/os.rs | block | `MessageBoxW` | both texts end in a zero and live through the call; no owner window is allowed |
| crates/blik-core/src/os.rs | block | `ShellExecuteW` | both texts end in a zero and live through the call; no owner, no arguments and no folder are allowed |
| crates/blik-core/src/os.rs | block | `glGetString` | a window of a class Windows itself has, never shown; each handle is looked at before it is used, and given back in the reverse order; the version t... |
| crates/blik-core/src/os.rs | block | `DwmSetWindowAttribute` | a number for a window and a live BOOL with its size; a window that is gone gives an error, which leaves nothing to hide |
| crates/blik-core/src/recycled.rs | block | `bin_of` | the path ends in a zero and the call is told how many letters `top` has |
| crates/blik-core/src/recycled.rs | block | `bin_of` | `top` ends in a zero, the call wrote it; `id` is as long as the call is told, and what is not wanted of the sizes is null, which the call allows |
| crates/blik-core/src/svg_helper.rs | block | `start` | a live descriptor and a plain number |
| crates/blik-core/src/svg_helper.rs | block | `new` | ends the process at once, whatever its other thread is doing |
| crates/blik-core/src/svg_helper.rs | block | `set` | a plain call; an alarm without a handler ends the process |
| crates/blik-core/src/svg_helper.rs | block | `rest` | a plain call |
| crates/blik-core/src/svg_helper.rs | block | `new` | plain calls on this process. Not dumpable: a drawing that ends the helper is no crash to report. One arena: each thread's own would take 64 MB of t... |
| crates/blik-core/src/svg_helper.rs | block | `new` | a plain question |
| crates/blik-core/src/svg_helper.rs | block | `set` | a live struct; an alarm without a handler ends the process |
| crates/blik-core/src/svg_helper.rs | block | `rest` | a plain call |
| crates/blik-core/src/svg_helper.rs | block | `new` | plain calls; the job lives until the process ends. No error box for a drawing that ends it |
| crates/blik-core/src/svg_helper.rs | block | `set` | a live job and a struct of the size given, laid out as winnt.h has it |
| crates/blik-core/src/temp_root.rs | block | `temp_root` | a function of this program, which only takes an empty folder away |
| crates/blik-core/src/testutil.rs | block | `fifo` | a NUL-terminated path that outlives the call; mkfifo touches nothing else |
| crates/blik-core/src/turbo.rs | block | `drop` | created by tj3Init, destroyed exactly once here |
| crates/blik-core/src/turbo.rs | block | `get` | a live handle; tj3Get only reads one of its parameters |
| crates/blik-core/src/turbo.rs | block | `set` | a live handle; tj3Set checks the value |
| crates/blik-core/src/turbo.rs | block | `error` | a live handle; the text is NUL-terminated and lives until the next call |
| crates/blik-core/src/turbo.rs | block | `open` | tj3Init takes a plain integer and gives a handle or null |
| crates/blik-core/src/turbo.rs | block | `open` | a live handle and a live slice of `len` bytes |
| crates/blik-core/src/turbo.rs | block | `decode` | a live handle; the library checks the factor against its own list |
| crates/blik-core/src/turbo.rs | block | `rows` | a live handle and slice; a cropping region needs the header read again before it |
| crates/blik-core/src/turbo.rs | block | `write` | a live handle and slice. libjpeg-turbo reads the header of these same bytes again and writes the scaled picture, or the region's rows, at `pitch` b... |
| crates/blik-core/src/watch/fsevents.rs | block | `told` | FSEvents gives `n` flags and, by the stream's own flags, a CFArray of `n` dictionaries with these two keys; all of it lives until this function ret... |
| crates/blik-core/src/watch/fsevents.rs | block | `told` | the sender `Stream` made, dropped only after the last call of this function |
| crates/blik-core/src/watch/fsevents.rs | fn | `path_of` | `text` is a live CFString or null. |
| crates/blik-core/src/watch/fsevents.rs | block | `path_of` | a live CFString, which is an NSString; its own letters, where the file system's way of asking takes accents apart |
| crates/blik-core/src/watch/fsevents.rs | block | `start` | a struct of plain numbers and letters, for which zeros are a value |
| crates/blik-core/src/watch/fsevents.rs | block | `start` | a live C string and a live struct, which the call fills |
| crates/blik-core/src/watch/fsevents.rs | block | `start` | statfs ends the name with a NUL, and zeros are one |
| crates/blik-core/src/watch/fsevents.rs | block | `start` | each object is looked at before it is used and released once; the stream keeps the paths and the queue it needs; the sender stays until `drop`, or ... |
| crates/blik-core/src/watch/fsevents.rs | block | `nothing` | the stream and its queue, stopped and released once. The empty work runs after any callback that was under way, so nobody uses the sender when it goes |
| crates/blik-core/src/watch/inotify.rs | block | `fs_type` | `c` is a NUL-terminated path that outlives the call; `st` is a buffer of the struct's size that statfs fills; it is read only when statfs returned 0. |
| crates/blik-core/src/watch/inotify.rs | block | `fs_type` | statfs returned 0, so it wrote the whole struct. |
| crates/blik-core/src/watch/inotify.rs | block | `start` | inotify_init1 takes flags only; a negative result is an error, checked below. |
| crates/blik-core/src/watch/inotify.rs | block | `start` | `fd` is a new descriptor this function owns from here on. |
| crates/blik-core/src/watch/inotify.rs | block | `start` | `pipe` is a two-int array pipe2 fills; the result is checked. |
| crates/blik-core/src/watch/inotify.rs | block | `start` | pipe2 succeeded, so both ends are new descriptors owned here. |
| crates/blik-core/src/watch/inotify.rs | block | `drop` | `stop` is the pipe's open write end; one byte from a live local is written. |
| crates/blik-core/src/watch/inotify.rs | block | `add_watch` | `fd` is an open inotify descriptor and `c` a NUL-terminated path, both alive for the call; the result is checked. |
| crates/blik-core/src/watch/inotify.rs | block | `drop_below` | `fd` is the open inotify descriptor and `wd` one of its watches; an error (the watch already gone) changes nothing. |
| crates/blik-core/src/watch/inotify.rs | block | `watch_loop` | `fds` is a live array of two pollfd structs, its length passed with it. |
| crates/blik-core/src/watch/inotify.rs | block | `watch_loop` | `buf` is a live, writable buffer of `bytes` bytes; read writes at most that many and returns how many, or -1. |
| crates/blik-core/src/watch/inotify.rs | block | `watch_loop` | the first `got` bytes of `buf` were just written by read; u8 has no alignment or validity needs. |
| crates/blik-core/src/watch/windows.rs | block | `event` | no security attributes and no name; a manual event, not set. Null is an error, looked at below |
| crates/blik-core/src/watch/windows.rs | block | `event` | a new handle that nobody else owns |
| crates/blik-core/src/watch/windows.rs | block | `drop` | an event of our own, open until this struct is gone |
| crates/blik-core/src/watch/windows.rs | block | `run` | two open handles, their count passed with them |
| crates/blik-core/src/watch/windows.rs | block | `run` | the folder's handle and the request made with it, which is done: its event was set |
| crates/blik-core/src/watch/windows.rs | block | `run` | Windows wrote `got` bytes of the buffer, and nothing writes into it now; any byte is a u8 |
| crates/blik-core/src/watch/windows.rs | block | `ask` | an open folder; a buffer of `len` bytes and a request that both outlive the wait (`run` waits for the event or cancels before either goes away) |
| crates/blik-core/src/watch/windows.rs | block | `cancel` | the folder's handle and its one open request |
| crates/blik-core/src/webp.rs | block | `encode_lossy` | `pixels` holds height rows of `stride` bytes (checked above: RGBA length, or the RGB copy made from it); width / height fit in c_int (check_size ca... |
| crates/blik-core/src/webp.rs | block | `encode_lossy` | libwebp returned `len` valid bytes at `out`; they are copied before the buffer is released with libwebp's own free, exactly once. |
| crates/blik-core/src/webp.rs | block | `still_size` | as in decode_still below: the struct mirrors decoder ABI 0x0210, which libwebp checks in both Internal calls; GetFeatures only reads `bytes` (which... |
| crates/blik-core/src/webp.rs | block | `decode_still` | the structs above mirror <webp/decode.h> of decoder ABI 0x0210 field for field; libwebp checks that ABI in both Internal calls and refuses a mismat... |
| crates/blik-core/src/webp.rs | block | `drop` | created by WebPAnimEncoderNewInternal, deleted exactly once here. |
| crates/blik-core/src/webp.rs | block | `error` | the encoder is alive; libwebp returns a static or encoder-owned C string. |
| crates/blik-core/src/webp.rs | block | `error` | a NUL-terminated string owned by the encoder, read before it is freed. |
| crates/blik-core/src/webp.rs | block | `encode` | init writes every field of the (zeroed) struct; ABI matches the mirrored layout. |
| crates/blik-core/src/webp.rs | block | `encode` | a fully initialised config. |
| crates/blik-core/src/webp.rs | block | `encode` | init fills the options; loop_count 0 = forever. |
| crates/blik-core/src/webp.rs | block | `encode` | valid size and options; the result is owned by `Encoder`. |
| crates/blik-core/src/webp.rs | block | `encode` | init fills the picture; import copies the pixels into libwebp's buffer, which WebPPictureFree releases on every path below. |
| crates/blik-core/src/webp.rs | block | `encode` | a NULL frame marks the end (its timestamp is the last frame's end); Assemble allocates `data`, freed with WebPFree after the copy. |
| crates/blik-core/src/xmp.rs | block | `a_fifo_a_folder_or_a_huge_file_under_the_name_is_no_sidecar` | a valid NUL-terminated path; mkfifo touches nothing else. |
| crates/blik-core/tests/disk_full.rs | block | `new` | a signal ignored, a plain call; no other test runs in this process |
| crates/blik-core/tests/disk_full.rs | block | `limit` | a whole struct that lives as long as the call |
| crates/blik-jxl/src/lib.rs | fn | `budget_alloc` | `budget` is the [`Session`]'s live one. |
| crates/blik-jxl/src/lib.rs | block | `budget_alloc` | the caller's promise; atomics, for libjxl allocates on several threads |
| crates/blik-jxl/src/lib.rs | block | `budget_alloc` | a size above zero |
| crates/blik-jxl/src/lib.rs | block | `budget_alloc` | `block` has at least HEAD bytes, aligned for a usize |
| crates/blik-jxl/src/lib.rs | fn | `budget_free` | `budget` as in [`budget_alloc`]; `at` null or a block it gave, freed once. |
| crates/blik-jxl/src/lib.rs | block | `budget_free` | the caller's promises: the size stands HEAD bytes before what was given out |
| crates/blik-jxl/src/lib.rs | block | `drop` | both made in `open` (or still null), destroyed once, the decoder before the runner it uses; the budget is a field, so it outlives both |
| crates/blik-jxl/src/lib.rs | block | `open` | a live slice of `bytes.len()` bytes |
| crates/blik-jxl/src/lib.rs | block | `open` | libjxl copies the manager; its functions and the budget live as long as the session. The runner keeps to libjxl's own malloc: it holds threads, no ... |
| crates/blik-jxl/src/lib.rs | block | `open` | a live decoder and runner; `bytes` outlives the session (its lifetime), and is the whole file |
| crates/blik-jxl/src/lib.rs | block | `next` | a live decoder with its input set |
| crates/blik-jxl/src/lib.rs | block | `info` | a live decoder past its basic info; `info` is written whole on Success |
| crates/blik-jxl/src/lib.rs | block | `info` | written by the call above, which returned Success |
| crates/blik-jxl/src/lib.rs | block | `info` | a live runner; the suggestion is a plain function of the size |
| crates/blik-jxl/src/lib.rs | block | `decode_into` | a live decoder asking for its buffer; `format` and `need` are live locals |
| crates/blik-jxl/src/lib.rs | block | `decode_into` | `at` holds `have` writable bytes for the rest of this call (the caller's `AllocFn` promise); libjxl writes only there, only while this function runs |
| crates/blik-jxl/src/lib.rs | block | `profile` | a live decoder past its colour encoding; `size` is a live local |
| crates/blik-jxl/src/lib.rs | block | `profile` | as above; `icc` holds the `size` bytes libjxl asked for |
| crates/blik-jxl/src/lib.rs | block | `restore` | a live decoder; it lets go of `jpeg` and says how much of the buffer is unused |
| crates/blik-jxl/src/lib.rs | block | `restore` | a live decoder; `rest` stays where it is until the buffer is released |
| crates/blik-jxl/src/lib.rs | block | `restore` | as above |
| crates/blik-jxl/src/lib.rs | fn | `input` | `data` points at `len` readable bytes that stay alive for the call. |
| crates/blik-jxl/src/lib.rs | block | `input` | the caller's promise above |
| crates/blik-jxl/src/lib.rs | fn | `give` | `buf` is null or points at a writable [`abi::Buf`]. |
| crates/blik-jxl/src/lib.rs | block | `give` | the caller's promise above; the Vec's parts now belong to the host until `free` |
| crates/blik-jxl/src/lib.rs | fn | `c_decode` | The host's promises in [`abi::DecodeFn`]: `len` live bytes at `data`, `size` and `msg` null or writable, `alloc` a function that takes `ctx`. |
| crates/blik-jxl/src/lib.rs | block | `c_decode` | the host passes its own live bytes (abi::DecodeFn) |
| crates/blik-jxl/src/lib.rs | block | `c_decode` | the host's own callback with its own context, as abi::AllocFn says |
| crates/blik-jxl/src/lib.rs | block | `c_decode` | non-null, the host's live `Size` |
| crates/blik-jxl/src/lib.rs | block | `c_decode` | the host's live `Buf` (abi::DecodeFn) |
| crates/blik-jxl/src/lib.rs | block | `c_decode` | as above |
| crates/blik-jxl/src/lib.rs | fn | `c_profile` | `len` live bytes at `data`; `out` null or a writable [`abi::Buf`]. |
| crates/blik-jxl/src/lib.rs | block | `c_profile` | the host passes its own live bytes (abi::ProfileFn) |
| crates/blik-jxl/src/lib.rs | block | `c_profile` | the host's live `Buf` |
| crates/blik-jxl/src/lib.rs | fn | `c_restore` | `len` live bytes at `data`; `out` and `msg` null or writable [`abi::Buf`]s. |
| crates/blik-jxl/src/lib.rs | block | `c_restore` | the host passes its own live bytes (abi::RestoreFn) |
| crates/blik-jxl/src/lib.rs | block | `c_restore` | the host's live `Buf` |
| crates/blik-jxl/src/lib.rs | block | `c_restore` | as above |
| crates/blik-jxl/src/lib.rs | block | `c_restore` | as above |
| crates/blik-jxl/src/lib.rs | fn | `c_free` | `buf` null, or a [`abi::Buf`] this module filled (or EMPTY), given back once. |
| crates/blik-jxl/src/lib.rs | block | `c_free` | non-null, the host's `Buf` |
| crates/blik-jxl/src/lib.rs | block | `c_free` | the parts `give` took from a Vec<u8> of this module's allocator, given back once |
| crates/blik-jxl/src/lib.rs | block | `c_free` | as above |
<!-- generated by scripts/unsafe-inventory.py: end -->
