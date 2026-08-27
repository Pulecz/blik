# vendor/eframe - eframe 0.36.1 with egui PR #8398 backported (Unda, journal 0049)

This directory is the crates.io `eframe 0.36.1` source with ONE function changed. It is wired
in through `[patch.crates-io] eframe = { path = "vendor/eframe" }` in the root `Cargo.toml`
(and `spikes/gui_cost/Cargo.toml`, so the bench measures the same loop), and excluded from the
workspace (`[workspace] exclude`). `Cargo.lock` lists `eframe 0.36.1` without a `source` line
while the patch is active.

## Why

eframe's native event loop (`src/native/run.rs`, `check_redraw_requests`) switched winit to
`ControlFlow::Poll` after `window.request_redraw()`. On Wayland winit delivers `RedrawRequested`
only once the compositor sends a frame callback; until then the loop busy-polls a whole core -
forever for an occluded surface (no callback ever comes; journal 0005), and for the rest of every
frame period for an app that requests an immediate repaint (journal 0047,
`spikes/gui_cost/RESULTS.md` Table 1: 99.5-100 %). Unda worked around it by forcing XWayland.

Upstream fixed it after the 0.36.1 release:

- issue: https://github.com/emilk/egui/issues/8326 (2026-07-19, "Reactive eframe application
  uses 100% of one core on mouse move", Wayland)
- fix: https://github.com/emilk/egui/pull/8398, merged in `master`; NOT in any crates.io
  release as of 2026-08-26 (newest eframe: 0.36.1, published 2026-08-07).

## The change (the two hunks of PR #8398, applied verbatim)

```diff
--- a/src/native/run.rs
+++ b/src/native/run.rs
@@ check_redraw_requests
                         log::trace!("request_redraw for {window_id:?}");
-                        event_loop.set_control_flow(ControlFlow::Poll);
+                        // Don't switch to `ControlFlow::Poll` here. `request_redraw`
+                        // is enough to wake the event loop, and on Wayland the
+                        // `RedrawRequested` event is only delivered once the
+                        // compositor sends a frame callback. Polling in the meantime
+                        // busy-loops a whole CPU core.
+                        // See https://github.com/emilk/egui/issues/8326.
                         window.request_redraw();
@@ check_redraw_requests (end)
+        // Always set an explicit, sleeping control flow. Previously we only set
+        // `WaitUntil` when a repaint was already scheduled, which meant that a
+        // `ControlFlow::Poll` set earlier was never undone once the last timed
+        // repaint had been consumed, leaving the loop spinning.
+        // See https://github.com/emilk/egui/issues/8326.
         let next_repaint_time = self.windows_next_repaint_times.values().min().copied();
-        if let Some(next_repaint_time) = next_repaint_time {
-            event_loop.set_control_flow(ControlFlow::WaitUntil(next_repaint_time));
-        }
+        event_loop.set_control_flow(match next_repaint_time {
+            Some(next_repaint_time) => ControlFlow::WaitUntil(next_repaint_time),
+            None => ControlFlow::Wait,
+        });
```

Why `Wait` is safe: winit 0.30.13's Wayland `Window::request_redraw` pings the event loop
(`platform_impl/linux/wayland/window/mod.rs`), the X11 one sends on the loop's channel
(`platform_impl/linux/x11/window.rs`), so a requested redraw always wakes a waiting loop.

## Provenance and license

Copied from `~/.cargo/registry/src/index.crates.io-*/eframe-0.36.1/` with the registry's
metadata files removed (`.cargo-ok`, `.cargo_checksum.json`, `.cargo_vcs_info.json`,
`Cargo.lock`, `Cargo.toml.orig`); `Cargo.toml` is the normalized manifest crates.io publishes.
eframe is licensed `MIT OR Apache-2.0` (its `license` field; the license texts live at the root
of the egui repository, https://github.com/emilk/egui, and are not part of the crate tarball).
Nothing else in the crate is modified.

## When to delete this directory

At the first eframe release that contains PR #8398: delete `vendor/eframe`, drop the
`[patch.crates-io]` sections from `Cargo.toml` and `spikes/gui_cost/Cargo.toml` and the
`exclude` entry, `cargo update -p eframe`, then rerun the native-Wayland rows of
`spikes/gui_cost/RESULTS.md` Table 4 (`free` must stay at bench-level CPU, the occluded row
at ~0 %).
