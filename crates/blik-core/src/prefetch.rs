//! Background prefetch window: a worker thread decodes the current image and its neighbors AHEAD of the
//! user, so next/prev is instant. This is the seam v0.1 exists to validate (DESIGN.md section 5,
//! "open-to-pixels fast path" + in-flight handoff).
//!
//! Model:
//! - The UI calls [`Prefetcher::focus`] whenever the current index changes.
//! - The worker decodes the focused index FIRST (in-flight handoff: if the user races ahead, the newest
//!   focus wins and the worker jumps to it after at most the one decode already in progress - the image
//!   crate cannot be cancelled mid-decode), then the neighbors within `radius`, into a shared cache.
//! - The UI reads the cache with [`Prefetcher::get`] each frame - a brief lock, NEVER a blocking decode on
//!   the UI thread. That is the whole point: the event loop must never stall on I/O.
//! - When a decode lands the worker calls the `wake` callback (the front-end wires this to a repaint), so
//!   the UI stays reactive: ~0% CPU while idle, a repaint exactly when a new image is ready.
//!
//! Memory is bounded by a decoded-byte budget (a viewer, not a DAM): the farthest images from the current
//! index are evicted first, the visible image never.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::decode::{decode, DecodeError};
use crate::source::Source;
use crate::DecodedImage;

/// Cap on retained decoded pixels. 16MP RGBA is ~64 MiB, so this keeps roughly 8 large images - plenty for
/// a browse window, small enough not to eat the machine.
const CACHE_BYTES_CAP: usize = 512 * 1024 * 1024;

#[derive(Default)]
struct Cache {
    ready: HashMap<usize, Arc<DecodedImage>>,
    failed: HashMap<usize, DecodeError>,
}

/// A handle to the background prefetch worker. Dropping it disconnects the channel and the worker exits.
pub struct Prefetcher {
    focus_tx: Sender<usize>,
    cache: Arc<Mutex<Cache>>,
    _worker: JoinHandle<()>,
}

impl Prefetcher {
    /// Spawn the worker over `sources`. `radius` neighbors on each side of the focused index are decoded
    /// ahead. `wake` is called after each decode lands - a front-end passes a repaint request.
    pub fn new(sources: Arc<[Source]>, radius: usize, wake: impl Fn() + Send + 'static) -> Self {
        let cache = Arc::new(Mutex::new(Cache::default()));
        let (focus_tx, focus_rx) = mpsc::channel::<usize>();
        let worker_cache = Arc::clone(&cache);
        let worker = std::thread::Builder::new()
            .name("blik-prefetch".into())
            .spawn(move || worker_loop(sources, radius, worker_cache, focus_rx, wake))
            .expect("spawn blik-prefetch thread");
        Prefetcher {
            focus_tx,
            cache,
            _worker: worker,
        }
    }

    /// Tell the worker the current index changed. Coalesced: only the newest focus matters.
    pub fn focus(&self, index: usize) {
        let _ = self.focus_tx.send(index);
    }

    /// The decoded image for `index`, if ready. Cheap - clones an `Arc`, holds the lock only briefly.
    pub fn get(&self, index: usize) -> Option<Arc<DecodedImage>> {
        self.cache.lock().unwrap().ready.get(&index).cloned()
    }

    /// A decode error recorded for `index`, if the file failed (so the UI can show it and not spin).
    pub fn error(&self, index: usize) -> Option<String> {
        self.cache
            .lock()
            .unwrap()
            .failed
            .get(&index)
            .map(|e| e.to_string())
    }
}

fn worker_loop(
    sources: Arc<[Source]>,
    radius: usize,
    cache: Arc<Mutex<Cache>>,
    focus_rx: Receiver<usize>,
    wake: impl Fn(),
) {
    let len = sources.len();
    if len == 0 {
        return;
    }
    // A center carried over from an interrupted window; else we block for the next focus.
    let mut pending: Option<usize> = None;

    loop {
        let mut center = match pending.take() {
            Some(c) => c,
            None => match focus_rx.recv() {
                Ok(c) => c,
                Err(_) => return, // UI dropped the Prefetcher.
            },
        };
        // Coalesce any already-queued focuses to the newest.
        while let Ok(c) = focus_rx.try_recv() {
            center = c;
        }

        // Decode the window nearest-first, bailing to re-center the instant a newer focus arrives.
        for idx in window_order(center, radius, len) {
            match focus_rx.try_recv() {
                Ok(mut newer) => {
                    while let Ok(c) = focus_rx.try_recv() {
                        newer = c;
                    }
                    pending = Some(newer);
                    break;
                }
                Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => {}
            }
            // Skip anything already decoded or already known-bad.
            {
                let c = cache.lock().unwrap();
                if c.ready.contains_key(&idx) || c.failed.contains_key(&idx) {
                    continue;
                }
            }
            let result = decode(&sources[idx]);
            {
                let mut c = cache.lock().unwrap();
                match result {
                    Ok(img) => {
                        c.ready.insert(idx, Arc::new(img));
                    }
                    Err(e) => {
                        c.failed.insert(idx, e);
                    }
                }
                evict_to_budget(&mut c, center);
            }
            wake();
        }
    }
}

/// Indices to decode around `center`, nearest first: center, +1, -1, +2, -2, ... within `radius`, clamped
/// to `[0, len)`.
fn window_order(center: usize, radius: usize, len: usize) -> Vec<usize> {
    let mut out = Vec::with_capacity(radius * 2 + 1);
    if center < len {
        out.push(center);
    }
    for d in 1..=radius {
        if center + d < len {
            out.push(center + d);
        }
        if center >= d {
            out.push(center - d);
        }
    }
    out
}

/// Drop decoded images farthest from `center` until the retained bytes fit the budget. The visible image
/// (`center`) is never evicted. `failed` entries are strings - kept cheaply within a small window.
fn evict_to_budget(cache: &mut Cache, center: usize) {
    let mut total: usize = cache.ready.values().map(|i| i.rgba.len()).sum();
    if total > CACHE_BYTES_CAP {
        let mut idxs: Vec<usize> = cache.ready.keys().copied().collect();
        // Farthest from center first.
        idxs.sort_by_key(|&i| std::cmp::Reverse(i.abs_diff(center)));
        for i in idxs {
            if total <= CACHE_BYTES_CAP {
                break;
            }
            if i == center {
                continue;
            }
            if let Some(img) = cache.ready.remove(&i) {
                total -= img.rgba.len();
            }
        }
    }
    cache.failed.retain(|&i, _| i.abs_diff(center) <= 8);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_order_is_nearest_first_and_clamped() {
        assert_eq!(window_order(0, 2, 5), vec![0, 1, 2]);
        assert_eq!(window_order(3, 2, 5), vec![3, 4, 2, 1]);
        assert_eq!(window_order(2, 2, 5), vec![2, 3, 1, 4, 0]);
    }
}
