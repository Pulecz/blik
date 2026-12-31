//! Structural edit write-back (v0.6, DESIGN sec 5 "Structural edit", O-6; gated by spike S8): rotate or
//! flip the FILE, not just the view. JPEG goes through libjpeg-turbo's lossless transform (DCT blocks are
//! reordered, never re-encoded - a rotate-there-and-back is byte-identical); PNG is decoded, rotated and
//! re-encoded (lossless by nature). Lossy formats (WebP/AVIF/HEIF/GIF) are REFUSED: re-encoding them
//! loses quality on every save, and blik's promise here is "no pixel harm" (owner ruling 2026-09-16).
//!
//! A JPEG whose edges are not MCU-aligned cannot be transformed losslessly. The original REFUSE-only
//! policy (spike S8) was superseded by the owner 2026-09-22: by default blik WARNS and, on a second
//! press of the same key, decodes + rotates + re-encodes at `[edit] jpeg_fallback_quality` (a real but
//! one-time generation loss; metadata segments are carried over). `[edit] jpeg_lossy_fallback = false`
//! restores the pure refusal.
//!
//! The written file is what the user SEES: the file's EXIF orientation and the viewer's own rotation are
//! composed with the requested op into one physical transform, and the EXIF Orientation tag is reset to 1
//! in place so EXIF-aware viewers do not rotate the already-rotated pixels again. The overwrite is atomic
//! (tmp beside the file + rename); `keep_mtime` restores the original mtime afterwards - a lossless
//! rotate does not change WHAT the photo is, so its timestamp survives by default (`[edit]
//! rotate_keeps_mtime`).

use std::path::{Path, PathBuf};

use crate::edit_undo::{
    memory_bytes, EditUndo, NoTrash, Opened, Sink, TrashBin, UndoMode, UndoPolicy,
};

/// A user-requested write-back operation. CW/CCW are 90-degree steps as seen on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditOp {
    RotateCW,
    RotateCCW,
    Rotate180,
    FlipHorizontal,
    FlipVertical,
}

/// An element of the dihedral group on the image: flip horizontally FIRST (maybe), then rotate clockwise
/// `quarters` 90-degree steps. Every EXIF orientation, view rotation and [`EditOp`] is one of these, and
/// composing them stays in the group - which is what lets one lossless transform express "EXIF x view x
/// requested op".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Orient {
    pub flip: bool,
    pub quarters: u8,
}

/// A view rotation's clockwise quarter turns.
impl From<u8> for Orient {
    fn from(quarters: u8) -> Orient {
        Orient::from_quarters(quarters)
    }
}

impl Orient {
    pub const IDENTITY: Orient = Orient {
        flip: false,
        quarters: 0,
    };

    /// The transform that makes pixels stored under EXIF orientation `o` display upright (the same table
    /// as [`crate::exif::apply_orientation`]). Unknown values behave as 1 (no-op).
    pub fn from_exif(o: u32) -> Orient {
        let (flip, quarters) = match o {
            2 => (true, 0),
            3 => (false, 2),
            4 => (true, 2),
            5 => (true, 1),
            6 => (false, 1),
            7 => (true, 3),
            8 => (false, 3),
            _ => (false, 0),
        };
        Orient { flip, quarters }
    }

    /// The EXIF orientation that shows a picture so: [`Orient::from_exif`] the other way round.
    pub fn exif(self) -> u32 {
        match (self.flip, self.quarters % 4) {
            (false, 0) => 1,
            (true, 0) => 2,
            (false, 2) => 3,
            (true, 2) => 4,
            (true, 1) => 5,
            (false, 1) => 6,
            (true, _) => 7,
            (false, _) => 8,
        }
    }

    /// Whether it swaps width and height.
    pub fn swaps_axes(self) -> bool {
        self.quarters % 2 == 1
    }

    /// `rotated 90 degrees, mirrored`; nothing without a turn.
    pub fn words(self) -> Option<String> {
        let turned = (self.quarters > 0)
            .then(|| format!("rotated {} degrees", u32::from(self.quarters) * 90));
        let words: Vec<String> = turned
            .into_iter()
            .chain(self.flip.then(|| "mirrored".to_string()))
            .collect();
        (!words.is_empty()).then(|| words.join(", "))
    }

    /// A pure view rotation (0..3 clockwise quarter turns).
    pub fn from_quarters(quarters: u8) -> Orient {
        Orient {
            flip: false,
            quarters: quarters % 4,
        }
    }

    /// `self` applied first, `other` applied to the result. A horizontal flip conjugates a rotation into
    /// its inverse (flipping then turning clockwise looks like turning counter-clockwise then flipping),
    /// hence the sign switch; the exhaustive unit test pins all 64 cases against reference pixel ops.
    /// The element that undoes `self`: a flip-containing element is its own inverse (a mirror twice
    /// is nothing), a pure rotation turns back.
    pub fn inverse(self) -> Orient {
        if self.flip {
            self
        } else {
            Orient::from_quarters((4 - self.quarters) % 4)
        }
    }

    pub fn then(self, other: Orient) -> Orient {
        let rotated = if other.flip {
            (4 - self.quarters) % 4
        } else {
            self.quarters
        };
        Orient {
            flip: self.flip ^ other.flip,
            quarters: (rotated + other.quarters) % 4,
        }
    }
}

impl EditOp {
    /// The op as a group element (relative to what is on screen).
    pub fn orient(self) -> Orient {
        let (flip, quarters) = match self {
            EditOp::RotateCW => (false, 1),
            EditOp::RotateCCW => (false, 3),
            EditOp::Rotate180 => (false, 2),
            EditOp::FlipHorizontal => (true, 0),
            EditOp::FlipVertical => (true, 2),
        };
        Orient { flip, quarters }
    }
}

/// The built-in `[edit] jpeg_fallback_quality`: visually lossless for a single generation.
pub const DEFAULT_JPEG_FALLBACK_QUALITY: u8 = 95;

/// How a write-back should behave; mirrors the `[edit]` config section plus the caller's confirm state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditOptions<'a> {
    /// Restore the file's mtime after the write (`[edit] rotate_keeps_mtime`). Applies to the lossy
    /// re-encode path too (owner ruling 2026-09-22: one mental model per operation).
    pub keep_mtime: bool,
    /// `[edit] jpeg_lossy_fallback`: offer the lossy re-encode when a lossless JPEG transform is
    /// impossible. `false` = refuse outright (the pre-2026-09-22 policy).
    pub jpeg_lossy_fallback: bool,
    /// `[edit] jpeg_fallback_quality` (1-100): the re-encode quality of the lossy fallback.
    pub jpeg_fallback_quality: u8,
    /// The caller saw [`WriteOutcome::NeedsLossyConfirm`] for this same file + op and the user pressed
    /// again: actually do the lossy re-encode this time.
    pub allow_lossy: bool,
    /// The files outside of their picture's folder that the user agreed to change ([`WriteOutcome::LeadsOut`]).
    pub agreed: &'a [PathBuf],
}

impl EditOptions<'_> {
    /// Options matching the built-in config defaults (lossy fallback on, quality 95, no confirm yet).
    pub fn new(keep_mtime: bool) -> Self {
        EditOptions {
            keep_mtime,
            jpeg_lossy_fallback: true,
            jpeg_fallback_quality: DEFAULT_JPEG_FALLBACK_QUALITY,
            allow_lossy: false,
            agreed: &[],
        }
    }
}

/// A successful [`write_transform`] or [`write_crop_undoable`] call: either the file was written, or the user has to agree
/// first (nothing touched yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The file was written; the string is the status-line message.
    Done(String),
    /// A lossless transform is impossible and the lossy fallback wants a second key press; the string is
    /// the warning for the status line. The file is untouched.
    NeedsLossyConfirm(String),
    /// The picture is a link to this file, which lies in another folder (D-529). A second call with it in
    /// [`EditOptions::agreed`] changes it.
    LeadsOut(PathBuf),
}

/// Rotate/flip `path` on disk so the result shows what the user sees plus `op`: the net transform is
/// (EXIF orientation to upright) then `view` (the list's turn, the view's clockwise quarters) then `op`. Returns a short
/// status message for the status line; every failure is a `String` the status line can show verbatim
/// (never a panic - the file is the user's).
///
/// The caller resets its view rotation to 0 on success (it is baked into the file now) and drops any
/// cached decode/thumbnail for `path`. On [`WriteOutcome::NeedsLossyConfirm`] the caller shows the
/// warning and retries with `allow_lossy = true` when the user presses the same key again.
pub fn write_transform(
    path: &Path,
    op: EditOp,
    view: impl Into<Orient>,
    options: &EditOptions,
) -> Result<WriteOutcome, String> {
    write_transform_undoable(path, op, view, options, UndoPolicy::OFF, &NoTrash)
        .map(|(outcome, _)| outcome)
}

/// [`write_transform`] that also leaves an undo record (D-048, D-053): a lossless write records its
/// inverse; the lossy fallback keeps the original in the `policy` store first (trash / memory) and
/// is refused, file untouched, when that store refuses.
pub fn write_transform_undoable(
    path: &Path,
    op: EditOp,
    view: impl Into<Orient>,
    options: &EditOptions,
    policy: UndoPolicy,
    bin: &dyn TrashBin,
) -> Result<(WriteOutcome, Option<EditUndo>), String> {
    let extra = view.into().then(op.orient());
    let mut sink = Sink::new(policy, bin, options.agreed);
    let wrote = write_extra(path, op, extra, options, &mut sink);
    let outcome = match (sink.asks, wrote) {
        (Some(real), _) => WriteOutcome::LeadsOut(real),
        (None, Ok(WriteOutcome::Done(msg))) => WriteOutcome::Done(msg + &sink.link_words),
        (None, other) => other?,
    };
    Ok((outcome, sink.record))
}

/// The write behind both: bake `extra` (on top of upright) into the file. `op` only words messages.
fn write_extra(
    path: &Path,
    op: EditOp,
    extra: Orient,
    options: &EditOptions,
    sink: &mut Sink,
) -> Result<WriteOutcome, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => jpeg::write(path, op, extra, options, sink),
        "png" => write_png(path, op, extra, options.keep_mtime, sink),
        _ => Err(format!(
            "write-back is lossless-only (JPEG, PNG) - .{ext} kept as is"
        )),
    }
}

/// Undo of a lossless rotate / flip: turn the file back by the inverse of `extra`. Lossless only -
/// if the inverse would need a re-encode, refuse (the file stays as the edit left it).
pub(crate) fn write_inverse(rec: &EditUndo, extra: Orient, keep_mtime: bool) -> Result<(), String> {
    let options = EditOptions {
        keep_mtime,
        jpeg_lossy_fallback: false,
        jpeg_fallback_quality: DEFAULT_JPEG_FALLBACK_QUALITY,
        allow_lossy: false,
        agreed: &[],
    };
    let (path, mut sink) = (rec.path(), Sink::undoing(rec));
    match write_extra(path, EditOp::RotateCW, extra.inverse(), &options, &mut sink)? {
        WriteOutcome::Done(_) => Ok(()),
        WriteOutcome::NeedsLossyConfirm(_) | WriteOutcome::LeadsOut(_) => {
            Err("undo: turning back is not lossless here - file kept as is".into())
        }
    }
}

/// How one file of a bulk write would go (T-046, D-091), judged from its header alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkClass {
    /// A JPEG whose edges allow the lossless transform.
    Lossless,
    /// A JPEG whose edges do not (not MCU-aligned): only the lossy re-encode can turn it.
    Reencode,
    /// A PNG: re-encoded, which is lossless.
    Png,
    /// Anything else (the reason, for the summary).
    Unsupported(String),
}

/// Classify `path`, shown with its list's `turn`, for `op` without decoding it: the JPEG header's size and
/// MCU against libjpeg-turbo's perfect-transform rule, after the file's own EXIF orientation.
pub fn bulk_class(path: &Path, turn: Orient, op: EditOp) -> BulkClass {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => jpeg::bulk_class(path, turn, op),
        "png" => BulkClass::Png,
        _ => BulkClass::Unsupported(format!(".{ext} is not written back")),
    }
}

/// What a bulk write did.
#[derive(Debug, Default)]
pub struct BulkResult {
    /// One undo record per written file (empty with `[edit] undo = "off"`).
    pub records: Vec<EditUndo>,
    /// The files written, in order.
    pub written: Vec<PathBuf>,
    pub lossless: usize,
    pub reencoded: usize,
    /// Left as they were: unsupported formats, unaligned JPEGs without `lossy`, and [`Self::again`].
    pub skipped: usize,
    /// More names of files in `written`: they show the new picture too.
    pub again: Vec<PathBuf>,
    /// How many of `written` are links (D-517).
    pub links: usize,
    /// How many of `skipped` are links to files in other folders that nobody agreed to (D-529).
    pub kept_links: usize,
    /// Errors, with the file name.
    pub failed: Vec<String>,
}

impl BulkResult {
    pub fn line(&self, op: EditOp) -> String {
        let mut s = format!(
            "{} {}: {} lossless, {} re-encoded, {} skipped",
            op_word(op),
            self.written.len(),
            self.lossless,
            self.reencoded,
            self.skipped
        );
        if let Some(first) = self.failed.first() {
            s.push_str(&format!(", {} failed ({first})", self.failed.len()));
        }
        match self.links {
            0 => {}
            1 => s.push_str("; one is a link: the file it leads to changed"),
            n => s.push_str(&format!("; {n} are links: the files they lead to changed")),
        }
        match self.kept_links {
            0 => {}
            1 => s.push_str("; one leads to another folder: left as it is"),
            n => s.push_str(&format!("; {n} lead to other folders: left as they are")),
        }
        s
    }
}

/// Write `op` into every file of `paths` (no view rotation): lossless where the header allows,
/// re-encoded where it does not and `lossy` is set (else skipped), PNG losslessly, others skipped.
/// `progress` is called once per file. A failure leaves that file as it was and the run goes on.
pub fn write_bulk(
    paths: &[(PathBuf, Orient)],
    op: EditOp,
    options: &EditOptions,
    lossy: bool,
    policy: UndoPolicy,
    bin: &dyn TrashBin,
    progress: &dyn Fn(),
) -> BulkResult {
    let mut r = BulkResult::default();
    let options = EditOptions {
        allow_lossy: lossy,
        ..*options
    };
    // Memory mode keeps every original of the run in RAM until the history lets go; the cap is the
    // run's total, so a 1000-photo run cannot hold 1000 originals (D-108).
    let mut held = 0u64;
    // two names of one file: it is turned once
    let mut turned = std::collections::HashSet::new();
    for (path, turn) in paths {
        // by any name, one of a linked folder too
        let real = path.canonicalize().unwrap_or_else(|_| path.clone());
        let class = bulk_class(path, *turn, op);
        let skip = match &class {
            BulkClass::Unsupported(_) => true,
            BulkClass::Reencode => !(lossy && options.jpeg_lossy_fallback),
            BulkClass::Lossless | BulkClass::Png => false,
        };
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if skip {
            r.skipped += 1;
        } else if turned.contains(&real) {
            r.skipped += 1;
            r.again.push(path.clone());
        } else if policy.mode == UndoMode::Memory && held + len > policy.memory_cap_bytes {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            r.failed.push(format!(
                "{name}: the run's originals are over [edit] undo_memory_mb = {} - kept as is",
                policy.memory_cap_bytes / (1024 * 1024)
            ));
        } else {
            match write_transform_undoable(path, op, *turn, &options, policy, bin) {
                Ok((WriteOutcome::Done(_), rec)) => {
                    if class == BulkClass::Reencode {
                        r.reencoded += 1;
                    } else {
                        r.lossless += 1;
                    }
                    held += rec.as_ref().map_or(0, memory_bytes);
                    r.records.extend(rec);
                    r.written.push(path.clone());
                    r.links += usize::from(path.is_symlink());
                    turned.insert(real);
                }
                // The header said lossless but libjpeg-turbo refused: left as is, like a skip.
                Ok((WriteOutcome::NeedsLossyConfirm(_), _)) => r.skipped += 1,
                Ok((WriteOutcome::LeadsOut(_), _)) => {
                    r.skipped += 1;
                    r.kept_links += 1;
                }
                Err(e) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    r.failed.push(format!("{name}: {e}"));
                }
            }
        }
        progress();
    }
    r
}

/// `blik optimize` for a JPEG (T-038): the same DCT data re-entropy-coded by libjpeg-turbo with
/// optimized Huffman tables (or progressive coding), every marker copied. `Ok(None)` = this build
/// has no libjpeg-turbo.
pub fn optimize_jpeg(bytes: &[u8], progressive: bool) -> Result<Option<Vec<u8>>, String> {
    jpeg::optimize_bytes(bytes, progressive)
}

/// A crop region in DISPLAY space: the pixels the user sees (EXIF orientation and the view rotation
/// already applied). Spike S9 pinned that turbojpeg applies the crop AFTER the transform op, in
/// destination space - so what the user frames on screen is exactly the region the transform takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

/// The grid the crop ORIGIN must sit on in display space, for the UI to snap to. JPEG: the MCU size of
/// the file's subsampling, axes swapped when the net transform (EXIF x view rotation) swaps them (spike
/// S9 R2c). Everything else (PNG, or a build without `turbo`): (1, 1) - pixel-exact.
pub fn crop_grid(path: &Path, view: impl Into<Orient>) -> (u32, u32) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if ext == "jpg" || ext == "jpeg" {
        jpeg::crop_grid(path, view.into()).unwrap_or((1, 1))
    } else {
        (1, 1)
    }
}

/// Crop `path` on disk to `rect`, framed on what the user SEES (EXIF orientation + `view`
/// baked in, like [`write_transform`]). JPEG = one lossless turbojpeg transform (op + dest-space crop,
/// `perfect`); the UI snaps the origin to [`crop_grid`], and an off-grid rect is refused here as
/// defense. PNG = decode, orient, pixel crop, re-encode. A crop changes WHAT the photo is, so the
/// mtime always updates - no config key (owner ruling 2026-09-16).
pub fn write_crop(path: &Path, rect: CropRect, view: impl Into<Orient>) -> Result<String, String> {
    match write_crop_undoable(path, rect, view, UndoPolicy::OFF, &NoTrash, &[])?.0 {
        WriteOutcome::Done(msg) | WriteOutcome::NeedsLossyConfirm(msg) => Ok(msg),
        WriteOutcome::LeadsOut(real) => Err(format!("it is a link to {}", real.display())),
    }
}

/// [`write_crop`] that keeps the original in the `policy` store first (D-048, D-053) and returns
/// the undo record; a refused store refuses the crop, file untouched. `agreed` as in [`EditOptions`].
pub fn write_crop_undoable(
    path: &Path,
    rect: CropRect,
    view: impl Into<Orient>,
    policy: UndoPolicy,
    bin: &dyn TrashBin,
    agreed: &[PathBuf],
) -> Result<(WriteOutcome, Option<EditUndo>), String> {
    if rect.w == 0 || rect.h == 0 {
        return Err("crop region is empty - file kept as is".to_string());
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let mut sink = Sink::new(policy, bin, agreed);
    let wrote = match ext.as_str() {
        "jpg" | "jpeg" => jpeg::crop(path, rect, view.into(), &mut sink),
        "png" => crop_png(path, rect, view.into(), &mut sink),
        _ => Err(format!(
            "write-back is lossless-only (JPEG, PNG) - .{ext} kept as is"
        )),
    };
    let outcome = match sink.asks {
        Some(real) => WriteOutcome::LeadsOut(real),
        None => WriteOutcome::Done(wrote? + &sink.link_words),
    };
    Ok((outcome, sink.record))
}

/// PNG crop: decode, apply the view rotation, cut the rect (clamped to the image), re-encode.
/// Pixel-exact; the mtime moves (content changed).
fn crop_png(path: &Path, rect: CropRect, view: Orient, sink: &mut Sink) -> Result<String, String> {
    let _picture = crate::share::Scope::enter();
    let (from, img, exif) = open_png(path, sink)?;
    let oriented = apply_orient_dynamic(&img, exif.then(view));
    if rect.x >= oriented.width() || rect.y >= oriented.height() {
        return Err("crop region is outside the image - file kept as is".to_string());
    }
    let w = rect.w.min(oriented.width() - rect.x);
    let h = rect.h.min(oriented.height() - rect.y);
    let out = oriented.crop_imm(rect.x, rect.y, w, h);
    let mut bytes = Vec::new();
    out.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("encode PNG: {e}"))?;
    sink.commit(from, &bytes, false)?;
    Ok(format!("cropped to {w}x{h} on disk (PNG re-encoded)"))
}

/// The PNG at `path` as it is stored, and the turn its EXIF asks for (T-621: a turn or a cut was made as if it had none, on
/// another part of the picture than the one shown).
fn open_png(path: &Path, sink: &mut Sink) -> Result<(Opened, image::DynamicImage, Orient), String> {
    let from = sink.open(path)?;
    let img = crate::decode::open_image(&from.bytes)
        .map_err(|e| format!("decode {}: {e}", path.display()))?;
    let turn = crate::exif::read_orientation_bytes(&from.bytes).unwrap_or(1);
    Ok((from, img, Orient::from_exif(turn)))
}

fn op_word(op: EditOp) -> &'static str {
    match op {
        EditOp::RotateCW => "rotated right",
        EditOp::RotateCCW => "rotated left",
        EditOp::Rotate180 => "rotated 180",
        EditOp::FlipHorizontal => "flipped horizontally",
        EditOp::FlipVertical => "flipped vertically",
    }
}

#[cfg(feature = "turbo")]
fn op_verb(op: EditOp) -> &'static str {
    match op {
        EditOp::RotateCW => "rotate right",
        EditOp::RotateCCW => "rotate left",
        EditOp::Rotate180 => "rotate 180",
        EditOp::FlipHorizontal => "flip horizontally",
        EditOp::FlipVertical => "flip vertically",
    }
}

/// PNG: decode, apply the net transform, re-encode. `DynamicImage` keeps the pixel type (16-bit and
/// grayscale PNGs round-trip as themselves), and PNG encoding is lossless, so this is pixel-exact.
/// The PNG written has no EXIF, so what that said of the picture's turn goes into the pixels, as for a JPEG.
fn write_png(
    path: &Path,
    op: EditOp,
    extra: Orient,
    keep_mtime: bool,
    sink: &mut Sink,
) -> Result<WriteOutcome, String> {
    let _picture = crate::share::Scope::enter();
    let (from, img, exif) = open_png(path, sink)?;
    let out = apply_orient_dynamic(&img, exif.then(extra));
    let mut bytes = Vec::new();
    out.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("encode PNG: {e}"))?;
    sink.commit(from, &bytes, keep_mtime)?;
    Ok(WriteOutcome::Done(format!(
        "{} on disk (PNG re-encoded)",
        op_word(op)
    )))
}

/// What [`upright_jpeg`] made of a JPEG.
#[derive(Debug, PartialEq, Eq)]
pub enum Upright {
    /// Orientation already 1 (or no EXIF): nothing to turn.
    Already,
    /// Turned without re-encoding; Orientation reset to 1.
    Lossless(Vec<u8>),
    /// Edges not MCU-aligned: re-encoded at the asked quality; Orientation reset to 1.
    Reencoded(Vec<u8>),
    /// Edges not MCU-aligned and no lossy quality given: nothing written.
    Unaligned,
}

/// Bake a JPEG's EXIF orientation into its pixels and reset the tag (`blik orient`, D-075): lossless when
/// libjpeg-turbo can turn it perfectly; otherwise [`Upright::Unaligned`], or with `lossy_quality` a
/// re-encode at that quality. Metadata segments are kept.
pub fn upright_jpeg(bytes: &[u8], lossy_quality: Option<u8>) -> Result<Upright, String> {
    jpeg::upright(bytes, lossy_quality)
}

/// Apply an [`Orient`] (flip first, then clockwise quarter turns) to a decoded image.
fn apply_orient_dynamic(img: &image::DynamicImage, net: Orient) -> image::DynamicImage {
    let mut out = if net.flip { img.fliph() } else { img.clone() };
    for _ in 0..net.quarters {
        out = out.rotate90();
    }
    out
}

/// JPEG write-back: the lossless transform + the EXIF Orientation byte patch. Behind the default `turbo`
/// feature (system libjpeg-turbo via pkg-config); a build without it refuses with a message instead.
#[cfg(feature = "turbo")]
mod jpeg {
    use super::{
        op_verb, op_word, CropRect, EditOp, EditOptions, Opened, Orient, Sink, WriteOutcome,
    };
    use crate::jpeg_meta::{metadata_segments, patch_exif_orientation, splice_after_app0};
    use std::path::Path;

    /// Map a net [`Orient`] onto libjpeg-turbo's eight transform ops. Flip-then-rotate composes into the
    /// transpose family: flip + 1 quarter = transverse (TR-BL mirror), flip + 3 = transpose (TL-BR).
    fn transform_op(net: Orient) -> turbojpeg::TransformOp {
        use turbojpeg::TransformOp::*;
        match (net.flip, net.quarters) {
            (false, 0) => None,
            (false, 1) => Rot90,
            (false, 2) => Rot180,
            (false, 3) => Rot270,
            (true, 0) => Hflip,
            (true, 1) => Transverse,
            (true, 2) => Vflip,
            _ => Transpose, // (true, 3)
        }
    }

    pub fn write(
        path: &Path,
        op: EditOp,
        extra: Orient,
        options: &EditOptions,
        sink: &mut Sink,
    ) -> Result<WriteOutcome, String> {
        let from = sink.open(path)?;
        let bytes = &from.bytes;
        let exif_orientation = crate::exif::read_orientation_bytes(bytes).unwrap_or(1);
        let net = Orient::from_exif(exif_orientation).then(extra);
        let mut out = match transform_bytes(bytes, net)? {
            Turned::Lossless(out) => out,
            Turned::Impossible(e) if !options.jpeg_lossy_fallback => {
                // `[edit] jpeg_lossy_fallback = false`: the pre-2026-09-22 pure refusal.
                return Err(format!(
                    "lossless transform impossible (edges not MCU-aligned? {e}) - file kept as is"
                ));
            }
            Turned::Impossible(_) if !options.allow_lossy => {
                // Warn first; the file is untouched until the user presses the same key again.
                return Ok(WriteOutcome::NeedsLossyConfirm(format!(
                    "not MCU-aligned: {} will re-encode (lossy, quality {}) - press again to confirm",
                    op_verb(op),
                    options.jpeg_fallback_quality
                )));
            }
            Turned::Impossible(_) => {
                return reencode(from, net, exif_orientation, op, options, sink)
            }
        };
        if exif_orientation != 1 {
            // The transform copied the EXIF segment verbatim; without the reset every EXIF-aware viewer
            // would rotate the already-rotated pixels again. A patch failure on bytes whose orientation
            // we just read would mean a malformed-but-readable EXIF; refuse rather than write a lie.
            patch_exif_orientation(&mut out, 1)
                .map_err(|e| format!("EXIF orientation reset failed ({e}) - file kept as is"))?;
        }
        sink.commit(from, &out, options.keep_mtime)?;
        Ok(WriteOutcome::Done(format!(
            "{} on disk (lossless)",
            op_word(op)
        )))
    }

    /// The confirmed lossy fallback: [`reencode_bytes`] at the configured quality, the Orientation tag
    /// reset - same honesty rule as the lossless path.
    fn reencode(
        from: Opened,
        net: Orient,
        exif_orientation: u32,
        op: EditOp,
        options: &EditOptions,
        sink: &mut Sink,
    ) -> Result<WriteOutcome, String> {
        let quality = options.jpeg_fallback_quality.clamp(1, 100);
        let mut out = reencode_bytes(&from.bytes, net, quality)?;
        if exif_orientation != 1 {
            patch_exif_orientation(&mut out, 1)
                .map_err(|e| format!("EXIF orientation reset failed ({e}) - file kept as is"))?;
        }
        sink.commit(from, &out, options.keep_mtime)?;
        Ok(WriteOutcome::Done(format!(
            "{} on disk (re-encoded, quality {quality} - NOT lossless)",
            op_word(op)
        )))
    }

    /// libjpeg-turbo's perfect-transform rule (transupp.c `jtransform_perfect_transform`): which
    /// edges a transform moves to the top / left must be whole MCUs.
    pub(super) fn perfect_possible(net: Orient, w: usize, h: usize, mw: usize, mh: usize) -> bool {
        let (wa, ha) = (w.is_multiple_of(mw.max(1)), h.is_multiple_of(mh.max(1)));
        // The same (flip, quarters) -> op map as `transform_op`.
        match (net.flip, net.quarters % 4) {
            (false, 0) | (true, 3) => true, // none, transpose
            (false, 3) | (true, 0) => wa,   // rot270, hflip
            (false, 1) | (true, 2) => ha,   // rot90, vflip
            _ => wa && ha,                  // rot180, transverse
        }
    }

    /// [`super::bulk_class`] for a JPEG: the first 512 KiB hold the EXIF and the frame header.
    pub fn bulk_class(path: &Path, turn: Orient, op: EditOp) -> super::BulkClass {
        use std::io::Read;
        let mut head = Vec::new();
        let read =
            crate::os::open_file(path).and_then(|f| f.take(512 * 1024).read_to_end(&mut head));
        if let Err(e) = read {
            return super::BulkClass::Unsupported(format!("cannot read: {e}"));
        }
        let Ok(header) = turbojpeg::read_header(&head) else {
            return super::BulkClass::Unsupported("not a readable JPEG".into());
        };
        let o = crate::exif::read_orientation_bytes(&head).unwrap_or(1);
        let net = Orient::from_exif(o).then(turn).then(op.orient());
        let (mw, mh) = (header.subsamp.mcu_width(), header.subsamp.mcu_height());
        if perfect_possible(net, header.width, header.height, mw, mh) {
            super::BulkClass::Lossless
        } else {
            super::BulkClass::Reencode
        }
    }

    /// T-421 (auditer cc682197842de682): libjpeg-turbo's lossless transform asks whole-picture DCT
    /// coefficient arrays sized by the header (w x h x components x 2 bytes), with no limit of its
    /// own; the header's size is held to blik's decode ceiling (D-202) first, as
    /// [`reencode_bytes_within`] does, so a few-KB file claiming 65000 x 65000 is refused
    /// (libjpeg-turbo itself stops at 65500 px a side).
    pub(super) fn within_ceiling(bytes: &[u8], max_mb: usize) -> Result<(), String> {
        let header = turbojpeg::read_header(bytes).map_err(|e| format!("read JPEG header: {e}"))?;
        let side = |n: usize| u32::try_from(n).map_err(|e| e.to_string());
        let (w, h) = (side(header.width)?, side(header.height)?);
        // T-566: two bytes a sample and the picture twice, as read and as turned; at 4:4:4 that is three times the
        // RGBA the ceiling was held to
        let halves = match header.subsamp {
            turbojpeg::Subsamp::Gray => 2,
            turbojpeg::Subsamp::Sub2x1 | turbojpeg::Subsamp::Sub1x2 => 4,
            turbojpeg::Subsamp::Sub2x2
            | turbojpeg::Subsamp::Sub4x1
            | turbojpeg::Subsamp::Sub1x4 => 3,
            turbojpeg::Subsamp::None => 6,
            _ => 8,
        };
        // T-579: black is a fourth one, never made smaller
        let halves = match header.colorspace {
            turbojpeg::Colorspace::CMYK | turbojpeg::Colorspace::YCCK => halves + 2,
            _ => halves,
        };
        let need = u64::from(w) * u64::from(h) * halves * 2;
        // the crate's transformer takes no limit on passes; inside picture data these two bytes are always a scan
        let scans = bytes.windows(2).filter(|w| *w == [0xFF, 0xDA]).count();
        if scans > crate::turbo::SCANS as usize {
            return Err(format!("a JPEG in {scans} passes, more than blik takes"));
        }
        crate::decode::check_need((w, h), need, max_mb).map_err(|e| e.to_string())
    }

    fn transformer() -> Result<turbojpeg::Transformer, String> {
        turbojpeg::Transformer::new().map_err(|e| format!("libjpeg-turbo: {e}"))
    }

    /// [`super::optimize_jpeg`]: a transform with no operation, only the entropy-coding options;
    /// `copy_none` stays false, so every APPn / COM marker is copied.
    pub fn optimize_bytes(bytes: &[u8], progressive: bool) -> Result<Option<Vec<u8>>, String> {
        within_ceiling(bytes, crate::decode::max_mb())?;
        let mut transform = turbojpeg::Transform::op(turbojpeg::TransformOp::None);
        transform.optimize = true;
        transform.progressive = progressive;
        transformer()?
            .transform_to_vec(&transform, bytes)
            .map(Some)
            .map_err(|e| format!("libjpeg-turbo: {e}"))
    }

    /// What [`transform_bytes`] made of a JPEG.
    pub(super) enum Turned {
        Lossless(Vec<u8>),
        /// libjpeg-turbo refused the perfect transform (edges not MCU-aligned, or a damaged file); the
        /// string is its message.
        Impossible(String),
    }

    /// Turn `bytes` by `net` losslessly: DCT blocks reordered, metadata copied verbatim (the caller
    /// resets Orientation). `perfect` never lets libjpeg-turbo leave or trim partial MCU blocks - a JPEG
    /// whose width/height is not a multiple of the MCU size cannot be turned losslessly (spike S8 finding
    /// 2; trim would CUT up to 15 px); that is [`Turned::Impossible`], the caller's fallback ladder.
    pub(super) fn transform_bytes(bytes: &[u8], net: Orient) -> Result<Turned, String> {
        within_ceiling(bytes, crate::decode::max_mb())?;
        let mut transform = turbojpeg::Transform::op(transform_op(net));
        transform.perfect = true;
        let transformed = transformer()?.transform_to_vec(&transform, bytes);
        Ok(match transformed {
            Ok(out) => Turned::Lossless(crate::previews::drop_from_jpeg(&out)),
            Err(e) => Turned::Impossible(e.to_string()),
        })
    }

    /// Decode, apply `net` in pixel space, re-encode at `quality` with the original's chroma subsampling.
    /// turbojpeg emits a bare JFIF-only JPEG, so the original's metadata segments (EXIF / XMP / ICC /
    /// comments) are spliced back in; the Orientation tag is left for the caller to reset.
    pub(super) fn reencode_bytes(
        bytes: &[u8],
        net: Orient,
        quality: u8,
    ) -> Result<Vec<u8>, String> {
        reencode_bytes_within(bytes, net, quality, crate::decode::max_mb())
    }

    /// [`reencode_bytes`] under `max_mb`: the size libjpeg-turbo reads from the header is held to
    /// blik's decode ceiling (D-202) before the pixel buffer exists (T-301, the class of T-299).
    pub(super) fn reencode_bytes_within(
        bytes: &[u8],
        net: Orient,
        quality: u8,
        max_mb: usize,
    ) -> Result<Vec<u8>, String> {
        let header = turbojpeg::read_header(bytes).map_err(|e| format!("read JPEG header: {e}"))?;
        let (pixels, w, h) = crate::turbo::Jpeg::open(bytes)
            .map_err(|e| format!("read JPEG header: {e}"))?
            .decode((1, 1), crate::turbo::Pixels::Rgb, max_mb)
            .map_err(crate::decode::DecodeError::why)?;
        let img = image::RgbImage::from_raw(w, h, pixels)
            .ok_or_else(|| "decoded pixel buffer has the wrong size".to_string())?;
        let rotated =
            super::apply_orient_dynamic(&image::DynamicImage::ImageRgb8(img), net).to_rgb8();
        let mut compressor =
            turbojpeg::Compressor::new().map_err(|e| format!("libjpeg-turbo: {e}"))?;
        compressor
            .set_subsamp(header.subsamp)
            .map_err(|e| format!("libjpeg-turbo: {e}"))?;
        compressor
            .set_quality(quality.clamp(1, 100) as i32)
            .map_err(|e| format!("libjpeg-turbo: {e}"))?;
        let mut out = compressor
            .compress_to_vec(turbojpeg::Image {
                pixels: rotated.as_raw().as_slice(),
                width: rotated.width() as usize,
                pitch: rotated.width() as usize * 3,
                height: rotated.height() as usize,
                format: turbojpeg::PixelFormat::RGB,
            })
            .map_err(|e| format!("re-encode JPEG: {e}"))?;
        let metadata = crate::previews::drop_from_segments(&metadata_segments(bytes));
        if !metadata.is_empty() {
            splice_after_app0(&mut out, &metadata);
        }
        Ok(out)
    }

    /// [`super::upright_jpeg`] with libjpeg-turbo.
    pub fn upright(bytes: &[u8], lossy_quality: Option<u8>) -> Result<super::Upright, String> {
        use super::Upright;
        let exif_orientation = crate::exif::read_orientation_bytes(bytes).unwrap_or(1);
        if exif_orientation == 1 {
            return Ok(Upright::Already);
        }
        let net = Orient::from_exif(exif_orientation);
        let (mut out, lossless) = match (transform_bytes(bytes, net)?, lossy_quality) {
            (Turned::Lossless(out), _) => (out, true),
            (Turned::Impossible(_), None) => return Ok(Upright::Unaligned),
            (Turned::Impossible(_), Some(q)) => (reencode_bytes(bytes, net, q)?, false),
        };
        patch_exif_orientation(&mut out, 1)
            .map_err(|e| format!("EXIF orientation reset failed ({e})"))?;
        Ok(if lossless {
            Upright::Lossless(out)
        } else {
            Upright::Reencoded(out)
        })
    }

    /// The net transform a view of this file shows: EXIF orientation to upright, then the view's.
    fn net_orient(bytes: &[u8], view: Orient) -> (Orient, u32) {
        let exif_orientation = crate::exif::read_orientation_bytes(bytes).unwrap_or(1);
        let net = Orient::from_exif(exif_orientation).then(view);
        (net, exif_orientation)
    }

    /// The display-space grid the crop origin must sit on: the MCU size of the file's subsampling,
    /// axes swapped when the net transform turns the image 90 degrees (spike S9 R2c: turbojpeg checks
    /// the crop region against the DESTINATION image's grid).
    pub fn crop_grid(path: &Path, view: Orient) -> Option<(u32, u32)> {
        let bytes = crate::os::read_file(path).ok()?;
        let header = turbojpeg::read_header(&bytes).ok()?;
        let (net, _) = net_orient(&bytes, view);
        let (mw, mh) = (
            header.subsamp.mcu_width() as u32,
            header.subsamp.mcu_height() as u32,
        );
        Some(if net.quarters % 2 == 1 {
            (mh, mw)
        } else {
            (mw, mh)
        })
    }

    /// Lossless crop: ONE turbojpeg transform carrying the net op (EXIF x view) plus the dest-space
    /// region, `perfect=true`. The caller framed `rect` on screen, which IS destination space (spike
    /// S9 R1); turbojpeg refuses an imperfect op (unaligned source + rotation), and the origin grid is
    /// re-checked here for a friendly message. The mtime always moves - content changed.
    pub fn crop(
        path: &Path,
        rect: CropRect,
        view: Orient,
        sink: &mut Sink,
    ) -> Result<String, String> {
        let from = sink.open(path)?;
        let bytes = &from.bytes;
        let header = turbojpeg::read_header(bytes).map_err(|e| format!("read JPEG header: {e}"))?;
        // T-421: the lossless crop's transform is held to the ceiling too
        within_ceiling(bytes, crate::decode::max_mb())
            .map_err(|e| format!("{e} - file kept as is"))?;
        let (net, exif_orientation) = net_orient(bytes, view);
        let (mw, mh) = (
            header.subsamp.mcu_width() as u32,
            header.subsamp.mcu_height() as u32,
        );
        let swapped = net.quarters % 2 == 1;
        let (gw, gh) = if swapped { (mh, mw) } else { (mw, mh) };
        if !rect.x.is_multiple_of(gw) || !rect.y.is_multiple_of(gh) {
            return Err(format!(
                "crop origin must sit on the {gw}x{gh} compression grid - file kept as is"
            ));
        }
        let (dest_w, dest_h) = if swapped {
            (header.height as u32, header.width as u32)
        } else {
            (header.width as u32, header.height as u32)
        };
        if rect.x >= dest_w || rect.y >= dest_h {
            return Err("crop region is outside the image - file kept as is".to_string());
        }
        let w = rect.w.min(dest_w - rect.x);
        let h = rect.h.min(dest_h - rect.y);
        let mut transform = turbojpeg::Transform::op(transform_op(net));
        transform.perfect = true;
        transform.crop = Some(turbojpeg::TransformCrop {
            x: rect.x as usize,
            y: rect.y as usize,
            width: Some(w as usize),
            height: Some(h as usize),
        });
        let mut out = transformer()?
            .transform_to_vec(&transform, bytes)
            .map_err(|e| format!("lossless crop impossible ({e}) - file kept as is"))?;
        // the camera's small copy still shows what was cut off
        out = crate::previews::drop_from_jpeg(&out);
        if exif_orientation != 1 {
            patch_exif_orientation(&mut out, 1)
                .map_err(|e| format!("EXIF orientation reset failed ({e}) - file kept as is"))?;
        }
        sink.commit(from, &out, false)?;
        Ok(format!("cropped to {w}x{h} on disk (lossless)"))
    }
}

#[cfg(not(feature = "turbo"))]
mod jpeg {
    use super::{CropRect, EditOp, EditOptions, Orient, Sink, WriteOutcome};
    use std::path::Path;

    pub fn write(
        _: &Path,
        _: EditOp,
        _: Orient,
        _: &EditOptions,
        _: &mut Sink,
    ) -> Result<WriteOutcome, String> {
        Err(
            "this build lacks lossless JPEG support (blik-core built without the `turbo` feature)"
                .into(),
        )
    }

    pub fn crop(_: &Path, _: CropRect, _: Orient, _: &mut Sink) -> Result<String, String> {
        Err(
            "this build lacks lossless JPEG support (blik-core built without the `turbo` feature)"
                .into(),
        )
    }

    pub fn optimize_bytes(_: &[u8], _: bool) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }

    pub fn bulk_class(_: &Path, _: Orient, _: EditOp) -> super::BulkClass {
        super::BulkClass::Unsupported("this build lacks lossless JPEG support".into())
    }

    pub fn crop_grid(_: &Path, _: Orient) -> Option<(u32, u32)> {
        None
    }

    pub fn upright(_: &[u8], _: Option<u8>) -> Result<super::Upright, String> {
        Err("JPEG turn not compiled in (blik-core built without the `turbo` feature)".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference: apply an Orient with image-crate pixel ops (flip first, then CW quarter turns).
    fn reference(img: &image::RgbImage, o: Orient) -> image::RgbImage {
        use image::imageops::{flip_horizontal, rotate90};
        let mut out = if o.flip {
            flip_horizontal(img)
        } else {
            img.clone()
        };
        for _ in 0..o.quarters {
            out = rotate90(&out);
        }
        out
    }

    /// A small asymmetric image: every orientation of it is distinct.
    fn probe() -> image::RgbImage {
        image::RgbImage::from_fn(3, 2, |x, y| {
            image::Rgb([x as u8 * 40, y as u8 * 90, (x + y) as u8])
        })
    }

    #[test]
    fn orient_compose_matches_pixel_ops_for_all_64_pairs() {
        let img = probe();
        for f1 in [false, true] {
            for r1 in 0..4u8 {
                for f2 in [false, true] {
                    for r2 in 0..4u8 {
                        let a = Orient {
                            flip: f1,
                            quarters: r1,
                        };
                        let b = Orient {
                            flip: f2,
                            quarters: r2,
                        };
                        let two_steps = reference(&reference(&img, a), b);
                        let one_step = reference(&img, a.then(b));
                        assert_eq!(two_steps, one_step, "compose broke for {a:?} then {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn exif_orients_match_apply_orientation() {
        // Orient::from_exif must agree with exif::apply_orientation, the decode path's table.
        let img = probe();
        for o in 1..=8u32 {
            let via_orient = reference(&img, Orient::from_exif(o));
            let decoded = crate::exif::apply_orientation(
                crate::DecodedImage {
                    width: img.width(),
                    height: img.height(),
                    rgba: image::DynamicImage::ImageRgb8(img.clone())
                        .to_rgba8()
                        .into_raw(),
                },
                o,
            );
            let via_exif = image::DynamicImage::ImageRgba8(
                image::RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba).unwrap(),
            )
            .to_rgb8();
            assert_eq!(via_orient, via_exif, "tables disagree for orientation {o}");
        }
    }

    #[test]
    fn editop_orients_are_what_they_say() {
        use image::imageops::{flip_horizontal, flip_vertical, rotate180, rotate270, rotate90};
        let img = probe();
        assert_eq!(reference(&img, EditOp::RotateCW.orient()), rotate90(&img));
        assert_eq!(reference(&img, EditOp::RotateCCW.orient()), rotate270(&img));
        assert_eq!(reference(&img, EditOp::Rotate180.orient()), rotate180(&img));
        assert_eq!(
            reference(&img, EditOp::FlipHorizontal.orient()),
            flip_horizontal(&img)
        );
        assert_eq!(
            reference(&img, EditOp::FlipVertical.orient()),
            flip_vertical(&img)
        );
    }

    fn scratch_dir(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("edit", name)
    }

    /// T-621: a PNG with an EXIF orientation. What is written is the picture as it was shown, turned or cut.
    #[test]
    fn a_png_with_an_orientation_is_turned_and_cut_as_it_is_shown() {
        let d = scratch_dir("png-exif");
        let shown = |p: &Path| {
            let bytes = std::fs::read(p).unwrap();
            let img = crate::decode::decode_first(Some("png"), &bytes).unwrap();
            image::RgbaImage::from_raw(img.width, img.height, img.rgba).unwrap()
        };
        let tiff = [
            &b"II\x2a\x00\x08\x00\x00\x00\x01\x00\x12\x01\x03\x00\x01\x00\x00\x00\x06\x00"[..],
            &[0; 6],
        ]
        .concat();
        let p = d.join("a.png");
        let fresh = || {
            let (img, mut png) = (probe(), Vec::new());
            let mut info = png::Info::with_size(img.width(), img.height());
            info.color_type = png::ColorType::Rgb;
            info.bit_depth = png::BitDepth::Eight;
            info.exif_metadata = Some(tiff.clone().into());
            let e = png::Encoder::with_info(&mut png, info).unwrap();
            e.write_header().unwrap().write_image_data(&img).unwrap();
            std::fs::write(&p, &png).unwrap();
            shown(&p)
        };
        let before = fresh();
        assert_eq!(before.dimensions(), (2, 3), "shown upright");
        done(write_transform(
            &p,
            EditOp::RotateCW,
            0,
            &EditOptions::new(true),
        ));
        assert_eq!(shown(&p), image::imageops::rotate90(&before));
        fresh();
        let rect = CropRect {
            x: 1,
            y: 1,
            w: 1,
            h: 2,
        };
        write_crop(&p, rect, 0).unwrap();
        assert_eq!(
            shown(&p),
            image::imageops::crop_imm(&before, 1, 1, 1, 2).to_image()
        );
    }

    /// T-621 (D-517): links among the marked. The file behind is turned once, however many names it has, and the line says
    /// how many are links.
    #[cfg(unix)]
    #[test]
    fn many_marked_turn_the_file_behind_a_link_once() {
        // reached through a linked folder, as everything below macOS' temporary folder is
        let (real, by) = (scratch_dir("links"), scratch_dir("links-by"));
        let d = by.join("folder");
        std::os::unix::fs::symlink(&*real, &d).unwrap();
        for n in ["a.png", "b.png"] {
            probe().save(d.join(n)).unwrap();
        }
        for (to, n) in [("a.png", "l.png"), ("b.png", "m.png")] {
            std::os::unix::fs::symlink(to, d.join(n)).unwrap();
        }
        let names = ["a.png", "l.png", "m.png"].map(|n| (d.join(n), Orient::from_quarters(0)));
        let r = write_bulk(
            &names,
            EditOp::RotateCW,
            &EditOptions::new(true),
            false,
            UndoPolicy::OFF,
            &NoTrash,
            &|| {},
        );
        assert_eq!((r.written.len(), r.skipped, r.links), (2, 1, 1), "{r:?}");
        assert_eq!(r.again, [d.join("l.png")]);
        let line = r.line(EditOp::RotateCW);
        assert!(
            line.ends_with("one is a link: the file it leads to changed"),
            "{line}"
        );
        for n in ["a.png", "b.png"] {
            assert_eq!(image::image_dimensions(d.join(n)).unwrap(), (2, 3), "{n}");
        }
        assert!(d.join("l.png").symlink_metadata().unwrap().is_symlink());
        let one = done(write_transform(
            &d.join("m.png"),
            EditOp::RotateCW,
            0,
            &EditOptions::new(true),
        ));
        let said = format!(
            "it is a link: the file in {} changed",
            d.canonicalize().unwrap().display()
        );
        assert!(one.ends_with(&said), "{one}");
    }

    /// D-529: a link that leads out of its folder is asked about before the file it leads to changes, by each kind of edit
    /// and once for many. A yes is for that one file.
    #[cfg(unix)]
    #[test]
    fn an_edit_that_would_leave_the_folder_asks_first() {
        let (shown, other) = (scratch_dir("asks"), scratch_dir("asks-other"));
        let (file, near) = (other.join("a.png"), shown.join("near.png"));
        for f in [&file, &near] {
            probe().save(f).unwrap();
        }
        let before = std::fs::read(&file).unwrap();
        let [out, inside] = ["out.png", "inside.png"].map(|n| shown.join(n));
        std::os::unix::fs::symlink(&file, &out).unwrap();
        std::os::unix::fs::symlink("near.png", &inside).unwrap();
        let real = file.canonicalize().unwrap();
        assert_eq!(crate::edit_undo::outside(&out), Some(real.clone()));
        assert_eq!(crate::edit_undo::outside(&inside), None);
        assert_eq!(crate::edit_undo::outside(&near), None);

        let options = EditOptions::new(true);
        let turn = |options: &EditOptions, p: &Path| {
            write_transform(p, EditOp::RotateCW, 0, options).unwrap()
        };
        let asks = WriteOutcome::LeadsOut(real.clone());
        assert_eq!(turn(&options, &out), asks);
        let rect = CropRect {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
        };
        let crop = |agreed: &[PathBuf]| {
            write_crop_undoable(&out, rect, 0, UndoPolicy::OFF, &NoTrash, agreed)
                .unwrap()
                .0
        };
        assert_eq!(crop(&[]), asks);
        assert_eq!(
            crop(std::slice::from_ref(&near)),
            asks,
            "a yes for another file"
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
        done(Ok(turn(&options, &inside)));

        let names = [&out, &near].map(|n| (n.clone(), Orient::from_quarters(0)));
        let bulk = |agreed: &[PathBuf]| {
            let options = EditOptions { agreed, ..options };
            let op = EditOp::RotateCW;
            write_bulk(
                &names,
                op,
                &options,
                false,
                UndoPolicy::OFF,
                &NoTrash,
                &|| {},
            )
        };
        let r = bulk(&[]);
        assert_eq!(
            (r.written.len(), r.skipped, r.kept_links),
            (1, 1, 1),
            "{r:?}"
        );
        let line = r.line(EditOp::RotateCW);
        assert!(
            line.ends_with("one leads to another folder: left as it is"),
            "{line}"
        );
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert_eq!(bulk(std::slice::from_ref(&real)).links, 1);
        assert_eq!(image::image_dimensions(&file).unwrap(), (2, 3));
        done(Ok(crop(&[real])));
        assert_eq!(image::image_dimensions(&file).unwrap(), (1, 1));
        assert!(out.is_symlink());
    }

    /// Unwrap a write that must have actually written (Done), returning its status message.
    fn done(result: Result<WriteOutcome, String>) -> String {
        match result.unwrap() {
            WriteOutcome::Done(msg) => msg,
            other => panic!("it asks first: {other:?}"),
        }
    }

    #[test]
    fn png_rotate_roundtrips_lossless_and_flips_dimensions() {
        let dir = scratch_dir("png");
        let path = dir.join("probe.png");
        let img = image::RgbImage::from_fn(30, 20, |x, y| {
            image::Rgb([
                (x * 7 % 256) as u8,
                (y * 11 % 256) as u8,
                ((x + y) % 256) as u8,
            ])
        });
        img.save(&path).unwrap();
        let msg = done(write_transform(
            &path,
            EditOp::RotateCW,
            0,
            &EditOptions::new(false),
        ));
        assert!(msg.contains("rotated right"), "{msg}");
        let rotated = image::open(&path).unwrap().to_rgb8();
        assert_eq!(rotated.dimensions(), (20, 30), "90 degrees swaps axes");
        done(write_transform(
            &path,
            EditOp::RotateCCW,
            0,
            &EditOptions::new(false),
        ));
        let back = image::open(&path).unwrap().to_rgb8();
        assert_eq!(back, img, "there-and-back is pixel-identical");
        assert!(
            !dir.join("probe.png.blik-tmp").exists(),
            "no tmp left behind"
        );
    }

    #[test]
    fn png_view_rotation_composes() {
        // View already rotated CW once + a CW write = 180 on disk.
        let dir = scratch_dir("png-view");
        let path = dir.join("probe.png");
        let img = probe();
        img.save(&path).unwrap();
        done(write_transform(
            &path,
            EditOp::RotateCW,
            1,
            &EditOptions::new(false),
        ));
        let on_disk = image::open(&path).unwrap().to_rgb8();
        assert_eq!(on_disk, image::imageops::rotate180(&img));
    }

    #[test]
    fn lossy_formats_are_refused() {
        let dir = scratch_dir("lossy");
        let path = dir.join("photo.webp");
        std::fs::write(&path, b"not really webp").unwrap();
        let err =
            write_transform(&path, EditOp::RotateCW, 0, &EditOptions::new(false)).unwrap_err();
        assert!(err.contains("lossless-only"), "{err}");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"not really webp",
            "file untouched"
        );
    }

    #[test]
    fn png_crop_is_exact_and_composes_with_view_rotation() {
        let dir = scratch_dir("png-crop");
        let path = dir.join("probe.png");
        let img = image::RgbImage::from_fn(40, 30, |x, y| {
            image::Rgb([
                (x * 6 % 256) as u8,
                (y * 8 % 256) as u8,
                ((x + y) % 256) as u8,
            ])
        });
        img.save(&path).unwrap();
        // View rotated CW once: the display is 30x40; crop a display rect.
        let rect = CropRect {
            x: 5,
            y: 7,
            w: 12,
            h: 20,
        };
        let msg = write_crop(&path, rect, 1).unwrap();
        assert!(msg.contains("cropped to 12x20"), "{msg}");
        let on_disk = image::open(&path).unwrap().to_rgb8();
        let display = image::imageops::rotate90(&img);
        let expect = image::imageops::crop_imm(&display, 5, 7, 12, 20).to_image();
        assert_eq!(on_disk, expect, "pixel-exact crop of what was on screen");
        assert!(!dir.join("probe.png.blik-tmp").exists());
    }

    #[test]
    fn crop_updates_mtime_always() {
        let dir = scratch_dir("crop-mtime");
        let path = dir.join("probe.png");
        probe().save(&path).unwrap();
        let old = filetime::FileTime::from_unix_time(1_600_000_000, 0);
        filetime::set_file_mtime(&path, old).unwrap();
        write_crop(
            &path,
            CropRect {
                x: 0,
                y: 0,
                w: 2,
                h: 2,
            },
            0,
        )
        .unwrap();
        let now =
            filetime::FileTime::from_last_modification_time(&std::fs::metadata(&path).unwrap());
        assert_ne!(now, old, "a crop changes the photo, so the mtime moves");
    }

    #[test]
    fn crop_refuses_lossy_formats_and_empty_rects() {
        let dir = scratch_dir("crop-lossy");
        let path = dir.join("photo.webp");
        std::fs::write(&path, b"not really webp").unwrap();
        let err = write_crop(
            &path,
            CropRect {
                x: 0,
                y: 0,
                w: 10,
                h: 10,
            },
            0,
        )
        .unwrap_err();
        assert!(err.contains("lossless-only"), "{err}");
        let empty = write_crop(
            &path,
            CropRect {
                x: 0,
                y: 0,
                w: 0,
                h: 5,
            },
            0,
        )
        .unwrap_err();
        assert!(empty.contains("empty"), "{empty}");
        assert_eq!(std::fs::read(&path).unwrap(), b"not really webp");
    }

    #[test]
    fn mtime_is_kept_or_updated_per_flag() {
        let dir = scratch_dir("mtime");
        let path = dir.join("probe.png");
        probe().save(&path).unwrap();
        let old = filetime::FileTime::from_unix_time(1_600_000_000, 0);
        filetime::set_file_mtime(&path, old).unwrap();
        done(write_transform(
            &path,
            EditOp::RotateCW,
            0,
            &EditOptions::new(true),
        ));
        let kept =
            filetime::FileTime::from_last_modification_time(&std::fs::metadata(&path).unwrap());
        assert_eq!(kept, old, "keep_mtime restores the original mtime");
        done(write_transform(
            &path,
            EditOp::RotateCW,
            0,
            &EditOptions::new(false),
        ));
        let updated =
            filetime::FileTime::from_last_modification_time(&std::fs::metadata(&path).unwrap());
        assert_ne!(updated, old, "without the flag the mtime moves");
    }

    // ---- JPEG paths (need the default `turbo` feature) ----

    fn trash_policy() -> UndoPolicy {
        UndoPolicy::new(crate::edit_undo::UndoMode::Trash, 1)
    }

    #[test]
    fn png_rotate_undo_brings_the_original_bytes_back() {
        use crate::edit_undo::{undo, Stamp, UndoMode};
        let dir = scratch_dir("png-undo-rot");
        let path = dir.join("probe.png");
        let img = image::RgbImage::from_fn(30, 20, |x, y| {
            image::Rgb([(x * 7 % 256) as u8, (y * 11 % 256) as u8, 9])
        });
        img.save(&path).unwrap();
        let original = std::fs::read(&path).unwrap();
        let original_stamp = Stamp::of(&path).unwrap();
        let bin = crate::edit_undo::tests::FolderTrash::new(&dir.join("bin"));
        // View turned CW + a horizontal flip; undo must still give back the file byte for byte
        // (D-108), not a re-encoded file with the same picture.
        let (outcome, rec) = write_transform_undoable(
            &path,
            EditOp::FlipHorizontal,
            1,
            &EditOptions::new(true),
            UndoPolicy::new(UndoMode::Trash, 1),
            &bin,
        )
        .unwrap();
        assert!(matches!(outcome, WriteOutcome::Done(_)));
        let rec = rec.expect("a lossless write records its original");
        assert!(matches!(rec, EditUndo::Trash { .. }));
        let edited = std::fs::read(&path).unwrap();
        assert_ne!(edited, original);
        let (_, redo) = undo(&rec, &bin, false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(
            Stamp::of(&path).unwrap(),
            original_stamp,
            "the mtime comes back too"
        );
        let (_, again) = undo(&redo, &bin, true).unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            edited,
            "redo puts the edit back"
        );
        undo(&again, &bin, false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    /// A record persisted by blik up to 0.6.22 (`kind = "inverse"`) still undoes after the update:
    /// the file is turned back to the original picture.
    #[test]
    fn an_old_inverse_record_still_turns_the_file_back() {
        use crate::edit_undo::{undo, NoTrash, Stamp};
        let dir = scratch_dir("png-undo-inverse");
        let path = dir.join("probe.png");
        let img = image::RgbImage::from_fn(30, 20, |x, y| {
            image::Rgb([(x * 7 % 256) as u8, (y * 11 % 256) as u8, 9])
        });
        img.save(&path).unwrap();
        let op = EditOp::FlipHorizontal;
        write_transform_undoable(
            &path,
            op,
            1,
            &EditOptions::new(true),
            UndoPolicy::OFF,
            &NoTrash,
        )
        .unwrap();
        let rec = EditUndo::Inverse {
            path: path.clone(),
            real: None,
            extra: Orient::from_quarters(1).then(op.orient()),
            keep_mtime: true,
            edited: Stamp::of(&path).unwrap(),
        };
        undo(&rec, &NoTrash, false).unwrap();
        assert_eq!(image::open(&path).unwrap().to_rgb8(), img);
    }

    fn as_they_are(paths: &[PathBuf]) -> Vec<(PathBuf, Orient)> {
        paths
            .iter()
            .map(|p| (p.clone(), Orient::IDENTITY))
            .collect()
    }

    #[test]
    fn an_orient_and_its_exif_number_are_the_same() {
        for o in 1..=8 {
            assert_eq!(Orient::from_exif(o).exif(), o);
        }
        let words = |o: u32| Orient::from_exif(o).words();
        assert_eq!(words(1), None);
        assert_eq!(words(2).unwrap(), "mirrored");
        assert_eq!(words(5).unwrap(), "rotated 90 degrees, mirrored");
    }

    /// T-553: a write bakes in what is seen: the camera's turn, the list's, then the key's.
    #[test]
    fn a_marked_set_is_written_as_its_list_shows_it() {
        let dir = scratch_dir("bulk-turned");
        let path = dir.join("p.png");
        probe().save(&path).unwrap();
        let turn = Orient {
            flip: true,
            quarters: 1,
        };
        let r = write_bulk(
            &[(path.clone(), turn)],
            EditOp::Rotate180,
            &EditOptions::new(true),
            false,
            UndoPolicy::OFF,
            &NoTrash,
            &|| {},
        );
        assert_eq!(r.written.len(), 1, "{:?}", r.failed);
        let want = apply_orient_dynamic(
            &image::DynamicImage::from(probe()),
            turn.then(EditOp::Rotate180.orient()),
        );
        assert_eq!(image::open(&path).unwrap().to_rgba8(), want.to_rgba8());
    }

    /// D-108: memory mode caps the bulk run's originals in total, not per file. The files past the
    /// cap are refused (untouched), so every written file keeps its undo.
    #[test]
    fn bulk_memory_undo_caps_the_whole_run() {
        use crate::edit_undo::{undo_all, UndoMode};
        let dir = scratch_dir("bulk-memory-cap");
        let paths: Vec<PathBuf> = (0..3).map(|i| dir.join(format!("p{i}.png"))).collect();
        for p in &paths {
            probe().save(p).unwrap();
        }
        let original = std::fs::read(&paths[0]).unwrap();
        let one = original.len() as u64;
        let policy = UndoPolicy {
            mode: UndoMode::Memory,
            memory_cap_bytes: 2 * one,
        };
        let r = write_bulk(
            &as_they_are(&paths),
            EditOp::RotateCW,
            &EditOptions::new(true),
            false,
            policy,
            &NoTrash,
            &|| {},
        );
        assert_eq!(
            (r.written.len(), r.records.len(), r.failed.len()),
            (2, 2, 1)
        );
        assert!(r.failed[0].contains("undo_memory_mb"), "{}", r.failed[0]);
        assert_eq!(
            std::fs::read(&paths[2]).unwrap(),
            original,
            "refused = untouched"
        );
        let (msg, reverses, _) = undo_all(&r.records, &NoTrash, false, &|| {});
        assert_eq!(reverses.len(), 2, "{msg}");
        for p in &paths {
            assert_eq!(std::fs::read(p).unwrap(), original);
        }
    }

    #[test]
    fn png_crop_undo_brings_the_original_bytes_back() {
        let dir = scratch_dir("png-undo-crop");
        let path = dir.join("probe.png");
        image::RgbImage::from_fn(40, 30, |x, y| image::Rgb([x as u8, y as u8, 3]))
            .save(&path)
            .unwrap();
        let original = std::fs::read(&path).unwrap();
        let bin = crate::edit_undo::tests::FolderTrash::new(&dir.join("bin"));
        let rect = CropRect {
            x: 2,
            y: 3,
            w: 10,
            h: 10,
        };
        let (_, rec) = write_crop_undoable(&path, rect, 0, trash_policy(), &bin, &[]).unwrap();
        assert_eq!(image::open(&path).unwrap().width(), 10);
        crate::edit_undo::undo(&rec.unwrap(), &bin, false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    #[cfg(feature = "turbo")]
    mod jpeg_tests {
        use super::*;

        /// Encode a gradient JPEG with turbojpeg at the given size/subsampling.
        fn synth_jpeg(w: u32, h: u32, subsamp: turbojpeg::Subsamp) -> Vec<u8> {
            let mut px = Vec::with_capacity((w * h * 3) as usize);
            for y in 0..h {
                for x in 0..w {
                    px.push((x * 255 / w) as u8);
                    px.push((y * 255 / h) as u8);
                    px.push(((x + y) % 256) as u8);
                }
            }
            let image = turbojpeg::Image {
                pixels: px.as_slice(),
                width: w as usize,
                pitch: (w * 3) as usize,
                height: h as usize,
                format: turbojpeg::PixelFormat::RGB,
            };
            let mut compressor = turbojpeg::Compressor::new().unwrap();
            compressor.set_subsamp(subsamp).unwrap();
            compressor.set_quality(90).unwrap();
            compressor.compress_to_vec(image).unwrap()
        }

        #[test]
        fn the_lossy_fallback_is_held_to_the_ceiling() {
            // 640 x 480 x 4 = 1.17 MB: over a 1 MB ceiling, under 2 MB
            let b = synth_jpeg(640, 480, turbojpeg::Subsamp::Sub2x2);
            let e = jpeg::reencode_bytes_within(&b, Orient::IDENTITY, 90, 1).unwrap_err();
            assert!(e.contains("over the 1 MB limit"), "{e}");
            assert!(jpeg::reencode_bytes_within(&b, Orient::IDENTITY, 90, 2).is_ok());
        }

        /// `b` with its baseline SOF0 header claiming `w` x `h` (the pixels stay the small ones).
        fn claiming(mut b: Vec<u8>, w: u16, h: u16) -> Vec<u8> {
            let at = b
                .windows(2)
                .position(|m| m == [0xff, 0xc0])
                .expect("a baseline SOF0");
            b[at + 5..at + 7].copy_from_slice(&h.to_be_bytes());
            b[at + 7..at + 9].copy_from_slice(&w.to_be_bytes());
            b
        }

        #[test]
        fn the_lossless_transforms_are_held_to_the_ceiling() {
            // T-421 (auditer cc682197842de682): the ceiling's own test, then a few-KB file whose
            // header claims 65000 x 65000 (15.7 GiB of RGBA, over the default 2048 MB) is refused by
            // the rotate / flip, the optimize and the crop before libjpeg-turbo sizes anything
            let b = synth_jpeg(640, 480, turbojpeg::Subsamp::Sub2x2);
            let e = jpeg::within_ceiling(&b, 1).unwrap_err();
            assert!(e.contains("over the 1 MB limit"), "{e}");
            assert!(jpeg::within_ceiling(&b, 2).is_ok());
            // T-566: both pictures count, at two bytes a sample: 640 x 480 at 4:4:4 are 3.6 MB there, 1.2 as RGBA
            let full = synth_jpeg(640, 480, turbojpeg::Subsamp::None);
            assert!(jpeg::within_ceiling(&full, 3).is_err());
            assert!(jpeg::within_ceiling(&full, 4).is_ok());
            // T-579 (auditer d6bda802): the fourth channel of a CMYK picture, whole at every subsampling
            let black = turbojpeg::Image {
                pixels: &vec![9u8; 320 * 256 * 4][..],
                width: 320,
                pitch: 320 * 4,
                height: 256,
                format: turbojpeg::PixelFormat::CMYK,
            };
            let black = turbojpeg::compress(black, 90, turbojpeg::Subsamp::None).unwrap();
            assert!(jpeg::within_ceiling(&black, 1).is_err(), "1.25 MB");
            assert!(jpeg::within_ceiling(&black, 2).is_ok());
            let huge = claiming(synth_jpeg(64, 64, turbojpeg::Subsamp::Sub2x2), 65000, 65000);
            assert_eq!(turbojpeg::read_header(&huge).unwrap().width, 65000);
            let refused = |e: String| e.contains("65000 x 65000") && e.contains("limit");
            match jpeg::transform_bytes(
                &huge,
                Orient {
                    flip: false,
                    quarters: 1,
                },
            ) {
                Err(e) => assert!(refused(e.clone()), "{e}"),
                Ok(_) => panic!("the transform ran on a 65000 x 65000 header"),
            }
            assert!(refused(jpeg::optimize_bytes(&huge, false).unwrap_err()));
            let dir = scratch_dir("huge");
            let path = dir.join("huge.jpg");
            std::fs::write(&path, &huge).unwrap();
            let rect = CropRect {
                x: 0,
                y: 0,
                w: 16,
                h: 16,
            };
            let e = jpeg::crop(
                &path,
                rect,
                Orient::IDENTITY,
                &mut Sink::new(UndoPolicy::OFF, &NoTrash, &[]),
            )
            .unwrap_err();
            assert!(refused(e.clone()) && e.ends_with("file kept as is"), "{e}");
            assert_eq!(std::fs::read(&path).unwrap(), huge);
        }

        /// Wrap `jpeg` with a minimal little-endian Exif APP1 whose IFD0 carries Orientation=`orient`.
        fn with_exif(jpeg: &[u8], orient: u16) -> Vec<u8> {
            let mut tiff: Vec<u8> = Vec::new();
            tiff.extend(b"II");
            tiff.extend(42u16.to_le_bytes());
            tiff.extend(8u32.to_le_bytes());
            tiff.extend(1u16.to_le_bytes());
            tiff.extend(0x0112u16.to_le_bytes());
            tiff.extend(3u16.to_le_bytes());
            tiff.extend(1u32.to_le_bytes());
            tiff.extend(orient.to_le_bytes());
            tiff.extend(0u16.to_le_bytes());
            tiff.extend(0u32.to_le_bytes());
            let mut app1 = vec![0xFF, 0xE1];
            app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
            app1.extend(b"Exif\0\0");
            app1.extend(tiff);
            let mut out = vec![0xFF, 0xD8];
            out.extend(app1);
            out.extend(&jpeg[2..]);
            out
        }

        fn decode(jpeg: &[u8]) -> image::RgbImage {
            image::load_from_memory_with_format(jpeg, image::ImageFormat::Jpeg)
                .unwrap()
                .to_rgb8()
        }

        /// Max per-channel difference; 90-degree lossless transforms decode within a few counts of
        /// decode-then-rotate (integer IDCT rounding, spike S8 finding 4), so those compare <= 4.
        fn max_diff(a: &image::RgbImage, b: &image::RgbImage) -> u8 {
            assert_eq!(a.dimensions(), b.dimensions());
            a.as_raw()
                .iter()
                .zip(b.as_raw())
                .map(|(x, y)| x.abs_diff(*y))
                .max()
                .unwrap_or(0)
        }

        #[test]
        fn jpeg_crop_and_lossy_rotate_undo_restore_the_bytes() {
            use crate::edit_undo::{undo, UndoMode};
            let dir = scratch_dir("jpeg-undo");
            let bin = crate::edit_undo::tests::FolderTrash::new(&dir.join("bin"));
            // Lossless crop, trash store: byte-identical original back.
            let path = dir.join("aligned.jpg");
            let original = with_exif(&synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x2), 6);
            std::fs::write(&path, &original).unwrap();
            let rect = CropRect {
                x: 16,
                y: 16,
                w: 32,
                h: 32,
            };
            let (_, rec) = write_crop_undoable(&path, rect, 0, trash_policy(), &bin, &[]).unwrap();
            undo(&rec.unwrap(), &bin, false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), original);
            // Confirmed lossy re-encode, memory store: byte-identical original back.
            let odd = dir.join("odd.jpg");
            let odd_original = synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&odd, &odd_original).unwrap();
            let confirmed = EditOptions {
                allow_lossy: true,
                ..EditOptions::new(false)
            };
            let (outcome, rec) = write_transform_undoable(
                &odd,
                EditOp::RotateCW,
                0,
                &confirmed,
                UndoPolicy::new(UndoMode::Memory, 1),
                &bin,
            )
            .unwrap();
            assert!(matches!(outcome, WriteOutcome::Done(ref m) if m.contains("NOT lossless")));
            let rec = rec.unwrap();
            assert!(matches!(rec, EditUndo::Memory { .. }));
            undo(&rec, &bin, false).unwrap();
            assert_eq!(std::fs::read(&odd).unwrap(), odd_original);
        }

        #[test]
        fn upright_jpeg_bakes_all_eight_orientations() {
            let plain = synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x2);
            let stored = decode(&plain);
            assert_eq!(upright_jpeg(&plain, None).unwrap(), Upright::Already);
            for o in 2..=8u16 {
                let src = with_exif(&plain, o);
                // the reference: what blik's viewer shows for the tagged file
                let shown = crate::exif::apply_orientation(
                    crate::DecodedImage {
                        width: stored.width(),
                        height: stored.height(),
                        rgba: image::DynamicImage::ImageRgb8(stored.clone())
                            .to_rgba8()
                            .into_raw(),
                    },
                    o as u32,
                );
                let shown = image::DynamicImage::ImageRgba8(
                    image::RgbaImage::from_raw(shown.width, shown.height, shown.rgba).unwrap(),
                )
                .to_rgb8();
                let Upright::Lossless(out) = upright_jpeg(&src, None).unwrap() else {
                    panic!("orientation {o}: aligned 160x96 4:2:0 turns losslessly");
                };
                assert_eq!(crate::exif::read_orientation_bytes(&out), Some(1), "{o}");
                assert!(max_diff(&decode(&out), &shown) <= 4, "orientation {o}");
            }
        }

        #[test]
        fn upright_jpeg_unaligned_is_skipped_or_reencoded() {
            let src = with_exif(&synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2), 6);
            assert_eq!(upright_jpeg(&src, None).unwrap(), Upright::Unaligned);
            let Upright::Reencoded(out) = upright_jpeg(&src, Some(95)).unwrap() else {
                panic!("--allow-lossy re-encodes");
            };
            assert_eq!(crate::exif::read_orientation_bytes(&out), Some(1));
            assert_eq!(decode(&out).dimensions(), (70, 100));
        }

        /// D-108: undoing a lossless JPEG rotate gives back the original file byte for byte (its
        /// EXIF orientation 6 included), in both stores.
        #[test]
        fn jpeg_rotate_undo_brings_the_original_bytes_back() {
            use crate::edit_undo::{undo, Stamp, UndoMode};
            for mode in [UndoMode::Trash, UndoMode::Memory] {
                let dir = scratch_dir(&format!("jpeg-undo-rot-{mode:?}"));
                let path = dir.join("probe.jpg");
                let plain = synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x2);
                let original = with_exif(&plain, 6);
                std::fs::write(&path, &original).unwrap();
                let original_stamp = Stamp::of(&path).unwrap();
                let bin = crate::edit_undo::tests::FolderTrash::new(&dir.join("bin"));
                let (outcome, rec) = write_transform_undoable(
                    &path,
                    EditOp::RotateCW,
                    1,
                    &EditOptions::new(false),
                    UndoPolicy::new(mode, 1),
                    &bin,
                )
                .unwrap();
                assert!(matches!(outcome, WriteOutcome::Done(_)), "{mode:?}");
                assert_ne!(std::fs::read(&path).unwrap(), original);
                undo(&rec.unwrap(), &bin, false).unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), original, "{mode:?}");
                assert_eq!(Stamp::of(&path).unwrap(), original_stamp, "{mode:?}");
            }
        }

        /// T-046: the header rule must agree with libjpeg-turbo for every op, edge and subsampling,
        /// or the bulk prompt would promise lossless writes that then re-encode (or the reverse).
        #[test]
        fn bulk_rule_matches_libjpeg_turbo_for_every_op_and_edge() {
            use turbojpeg::Subsamp::*;
            for subsamp in [Sub2x2, Sub2x1, None] {
                for (w, h) in [(160, 96), (100, 70), (160, 70), (100, 96)] {
                    let jpeg = synth_jpeg(w, h, subsamp);
                    let header = turbojpeg::read_header(&jpeg).unwrap();
                    for flip in [false, true] {
                        for quarters in 0..4 {
                            let net = Orient { flip, quarters };
                            let rule = super::super::jpeg::perfect_possible(
                                net,
                                header.width,
                                header.height,
                                subsamp.mcu_width(),
                                subsamp.mcu_height(),
                            );
                            let real = matches!(
                                super::super::jpeg::transform_bytes(&jpeg, net).unwrap(),
                                super::super::jpeg::Turned::Lossless(_)
                            );
                            assert_eq!(rule, real, "{subsamp:?} {w}x{h} {net:?}");
                        }
                    }
                }
            }
        }

        #[test]
        fn bulk_write_counts_skips_and_undo_all_restores() {
            let dir = scratch_dir("bulk");
            let aligned = synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x2);
            let unaligned = synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(dir.join("a.jpg"), &aligned).unwrap();
            std::fs::write(dir.join("b.jpg"), &unaligned).unwrap();
            probe().save(dir.join("c.png")).unwrap();
            std::fs::write(dir.join("d.gif"), b"GIF89a").unwrap();
            let paths: Vec<PathBuf> = ["a.jpg", "b.jpg", "c.png", "d.gif"]
                .iter()
                .map(|n| dir.join(n))
                .collect();
            assert_eq!(
                bulk_class(&paths[0], Orient::IDENTITY, EditOp::RotateCW),
                BulkClass::Lossless
            );
            assert_eq!(
                bulk_class(&paths[1], Orient::IDENTITY, EditOp::RotateCW),
                BulkClass::Reencode
            );
            assert_eq!(
                bulk_class(&paths[2], Orient::IDENTITY, EditOp::RotateCW),
                BulkClass::Png
            );
            assert!(matches!(
                bulk_class(&paths[3], Orient::IDENTITY, EditOp::RotateCW),
                BulkClass::Unsupported(_)
            ));
            // Flipping top-bottom needs the height aligned: 70 is not a multiple of 16.
            assert_eq!(
                bulk_class(&paths[1], Orient::IDENTITY, EditOp::FlipVertical),
                BulkClass::Reencode
            );

            let policy = UndoPolicy::new(crate::edit_undo::UndoMode::Memory, 64);
            let ticks = std::sync::atomic::AtomicUsize::new(0);
            let tick = || {
                ticks.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            };
            let opts = EditOptions::new(true);
            let r = write_bulk(
                &as_they_are(&paths),
                EditOp::RotateCW,
                &opts,
                false,
                policy,
                &NoTrash,
                &tick,
            );
            assert_eq!(
                (r.lossless, r.reencoded, r.skipped, r.failed.len()),
                (2, 0, 2, 0)
            );
            assert_eq!(ticks.load(std::sync::atomic::Ordering::Relaxed), 4);
            assert_eq!(
                std::fs::read(&paths[1]).unwrap(),
                unaligned,
                "skipped = untouched"
            );
            assert_eq!(
                decode(&std::fs::read(&paths[0]).unwrap()).dimensions(),
                (96, 160)
            );
            assert!(r
                .line(EditOp::RotateCW)
                .starts_with("rotated right 2: 2 lossless, 0 re-encoded, 2 skipped"));

            let lossy = write_bulk(
                &as_they_are(&paths[1..2]),
                EditOp::RotateCW,
                &opts,
                true,
                policy,
                &NoTrash,
                &tick,
            );
            assert_eq!((lossy.lossless, lossy.reencoded), (0, 1));
            assert_eq!(
                decode(&std::fs::read(&paths[1]).unwrap()).dimensions(),
                (70, 100)
            );

            let mut recs = r.records;
            recs.extend(lossy.records);
            let (msg, reverses, retry) = crate::edit_undo::undo_all(&recs, &NoTrash, false, &|| {});
            assert_eq!((reverses.len(), retry.len()), (3, 0), "{msg}");
            assert_eq!(decode(&std::fs::read(&paths[0]).unwrap()), decode(&aligned));
            assert_eq!(
                std::fs::read(&paths[1]).unwrap(),
                unaligned,
                "memory undo is byte-exact"
            );
            assert_eq!(image::open(&paths[2]).unwrap().width(), 3);
            let (_, again, _) = crate::edit_undo::undo_all(&reverses, &NoTrash, true, &|| {});
            assert_eq!(again.len(), 3, "redo turns all three again");
            assert_eq!(
                decode(&std::fs::read(&paths[0]).unwrap()).dimensions(),
                (96, 160)
            );
        }

        #[test]
        fn jpeg_rotate_is_lossless_there_and_back() {
            let dir = scratch_dir("jpeg");
            let path = dir.join("probe.jpg");
            // 160x96: multiples of 16, so 4:2:0 transforms are perfect.
            let original = synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&path, &original).unwrap();
            let msg = done(write_transform(
                &path,
                EditOp::RotateCW,
                0,
                &EditOptions::new(false),
            ));
            assert!(msg.contains("lossless"), "{msg}");
            let rotated = decode(&std::fs::read(&path).unwrap());
            assert_eq!(rotated.dimensions(), (96, 160));
            done(write_transform(
                &path,
                EditOp::RotateCCW,
                0,
                &EditOptions::new(false),
            ));
            let back = decode(&std::fs::read(&path).unwrap());
            assert_eq!(
                back,
                decode(&original),
                "there-and-back decodes byte-identical"
            );
        }

        #[test]
        fn jpeg_exif_orientation_is_baked_and_reset() {
            let dir = scratch_dir("jpeg-exif");
            let path = dir.join("probe.jpg");
            let plain = synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&path, with_exif(&plain, 6)).unwrap();
            // Orientation 6 + a CW write: on screen the image is upright (rot90) then rotated CW once
            // more = rot180 of the stored pixels.
            done(write_transform(
                &path,
                EditOp::RotateCW,
                0,
                &EditOptions::new(false),
            ));
            let out = std::fs::read(&path).unwrap();
            assert_eq!(
                crate::exif::read_orientation_bytes(&out),
                Some(1),
                "Orientation tag reset to 1"
            );
            let expect = image::imageops::rotate180(&decode(&plain));
            assert!(
                max_diff(&decode(&out), &expect) <= 4,
                "pixels = screen content + CW"
            );
        }

        #[test]
        fn jpeg_crop_is_lossless_and_frames_the_display() {
            let dir = scratch_dir("jpeg-crop");
            let path = dir.join("probe.jpg");
            // 4:4:4 (8x8 grid) + EXIF orientation 6: the display is the stored image rotated
            // 90 CW; the crop rect is framed on THAT (spike S9 R1: dest-space region).
            let plain = synth_jpeg(320, 240, turbojpeg::Subsamp::None);
            std::fs::write(&path, with_exif(&plain, 6)).unwrap();
            assert_eq!(
                crate::edit::crop_grid(&path, 0),
                (8, 8),
                "4:4:4 grid, swapped is still 8x8"
            );
            let rect = CropRect {
                x: 24,
                y: 40,
                w: 64,
                h: 96,
            };
            let msg = write_crop(&path, rect, 0).unwrap();
            assert!(msg.contains("cropped to 64x96"), "{msg}");
            assert!(msg.contains("lossless"), "{msg}");
            let out = std::fs::read(&path).unwrap();
            assert_eq!(
                crate::exif::read_orientation_bytes(&out),
                Some(1),
                "Orientation reset - the crop baked it in"
            );
            let display = image::imageops::rotate90(&decode(&plain));
            let expect = image::imageops::crop_imm(&display, 24, 40, 64, 96).to_image();
            assert!(
                max_diff(&decode(&out), &expect) <= 4,
                "pixels = the framed screen region (IDCT rounding tolerance)"
            );
        }

        /// auditer 90b3f2ba, 3ded5ea1: what was cut off stood in the file still, as the camera's small copy.
        #[test]
        fn no_write_with_other_pixels_keeps_an_old_picture() {
            use crate::previews::tests::{count, segments_with_old_pictures};
            let dir = scratch_dir("old-pictures");
            let mut photo = synth_jpeg(320, 240, turbojpeg::Subsamp::None);
            crate::jpeg_meta::splice_after_app0(&mut photo, &segments_with_old_pictures());
            assert_eq!(crate::exif::read_orientation_bytes(&photo), Some(6));
            let clean = |what: &str, bytes: &[u8]| {
                assert_eq!(count(bytes, "OLD PIC") + count(bytes, "TURE "), 0, "{what}");
            };
            let kept = |what: &str, bytes: &[u8]| {
                clean(what, bytes);
                for text in ["KEPT xmp", "KEPT iptc", "KEPT comment", "NOTE"] {
                    assert_eq!(count(bytes, text), 1, "{what}: {text}");
                }
            };
            let path = dir.join("crop.jpg");
            std::fs::write(&path, &photo).unwrap();
            let rect = CropRect {
                x: 24,
                y: 40,
                w: 64,
                h: 96,
            };
            write_crop(&path, rect, 0).unwrap();
            kept("crop", &std::fs::read(&path).unwrap());
            let turned = super::super::jpeg::upright(&photo, None).unwrap();
            let crate::edit::Upright::Lossless(turned) = turned else {
                panic!("a turn without loss");
            };
            kept("turn", &turned);
            let again = super::super::jpeg::reencode_bytes(&photo, Orient::from_exif(6), 90);
            kept("re-encoded", &again.unwrap());
            let meta = crate::encode::Meta::read(&photo);
            let shown = crate::decode::decode_bytes(None, &photo).unwrap();
            let img = &shown.frames[0].image;
            for format in crate::encode::CHOICES {
                let settings = crate::encode::Settings {
                    quality: 90,
                    avif_speed: 10,
                    webp_lossless: format.lossless,
                };
                let format = format.format;
                if format == crate::encode::Format::Avif && !crate::encode::AVIF_OUT {
                    continue;
                }
                let made = crate::encode::encode(img, format, settings, Some(&meta)).unwrap();
                clean(&format!("{format:?}"), &made.bytes);
                if format == crate::encode::Format::Jpeg {
                    kept("jpeg", &made.bytes);
                }
            }
        }

        #[test]
        fn jpeg_crop_off_grid_and_rotated_unaligned_are_refused() {
            let dir = scratch_dir("jpeg-crop-refuse");
            let path = dir.join("probe.jpg");
            let original = synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&path, &original).unwrap();
            // Off the 16x16 grid: friendly refusal, file untouched.
            let err = write_crop(
                &path,
                CropRect {
                    x: 5,
                    y: 0,
                    w: 32,
                    h: 32,
                },
                0,
            )
            .unwrap_err();
            assert!(err.contains("16x16 compression grid"), "{err}");
            // Unaligned source + a rotated view: the net op is imperfect, crop cannot rescue
            // it (spike S9 R2b) - refused, file untouched.
            let err = write_crop(
                &path,
                CropRect {
                    x: 0,
                    y: 0,
                    w: 32,
                    h: 32,
                },
                1,
            )
            .unwrap_err();
            assert!(err.contains("kept as is"), "{err}");
            // Unrotated crop on the same unaligned file works (op None is always perfect),
            // and a rect reaching past the edge is clamped.
            let msg = write_crop(
                &path,
                CropRect {
                    x: 16,
                    y: 16,
                    w: 999,
                    h: 999,
                },
                0,
            )
            .unwrap();
            assert!(msg.contains("cropped to 84x54"), "{msg}");
            let out = decode(&std::fs::read(&path).unwrap());
            assert_eq!(out.dimensions(), (84, 54));
            assert!(!dir.join("probe.jpg.blik-tmp").exists());
        }

        #[test]
        fn crop_grid_swaps_with_the_net_rotation() {
            let dir = scratch_dir("jpeg-grid");
            let path = dir.join("probe.jpg");
            // 4:2:2 = 16x8 MCU; a 90-degree net rotation swaps the display grid to 8x16.
            std::fs::write(&path, synth_jpeg(160, 96, turbojpeg::Subsamp::Sub2x1)).unwrap();
            assert_eq!(crate::edit::crop_grid(&path, 0), (16, 8));
            assert_eq!(crate::edit::crop_grid(&path, 1), (8, 16));
        }

        #[test]
        fn jpeg_unaligned_warns_then_reencodes_on_confirm() {
            let dir = scratch_dir("jpeg-odd");
            let path = dir.join("probe.jpg");
            // 100x70 is not a multiple of the 16x16 MCU: perfect transform impossible.
            let original = synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&path, &original).unwrap();
            // First press: a warning, nothing written.
            let outcome =
                write_transform(&path, EditOp::RotateCW, 0, &EditOptions::new(false)).unwrap();
            match &outcome {
                WriteOutcome::NeedsLossyConfirm(msg) => {
                    assert!(msg.contains("press again"), "{msg}");
                    assert!(msg.contains("quality 95"), "{msg}");
                }
                other => panic!("no question about the quality: {other:?}"),
            }
            assert_eq!(
                std::fs::read(&path).unwrap(),
                original,
                "file untouched before the confirm"
            );
            // Second press (allow_lossy): re-encoded, dimensions swapped, pixels close to the
            // decode-then-rotate reference (one lossy generation at quality 95).
            let confirmed = EditOptions {
                allow_lossy: true,
                ..EditOptions::new(false)
            };
            let msg = done(write_transform(&path, EditOp::RotateCW, 0, &confirmed));
            assert!(msg.contains("NOT lossless"), "{msg}");
            let out = std::fs::read(&path).unwrap();
            let rotated = decode(&out);
            assert_eq!(rotated.dimensions(), (70, 100));
            let expect = image::imageops::rotate90(&decode(&original));
            assert!(
                max_diff(&rotated, &expect) <= 24,
                "one quality-95 generation stays close to the reference"
            );
            assert!(!dir.join("probe.jpg.blik-tmp").exists());
        }

        #[test]
        fn jpeg_unaligned_pure_refusal_when_fallback_disabled() {
            let dir = scratch_dir("jpeg-odd-refuse");
            let path = dir.join("probe.jpg");
            let original = synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&path, &original).unwrap();
            let refuse = EditOptions {
                jpeg_lossy_fallback: false,
                ..EditOptions::new(false)
            };
            let err = write_transform(&path, EditOp::RotateCW, 0, &refuse).unwrap_err();
            assert!(err.contains("kept as is"), "{err}");
            assert_eq!(
                std::fs::read(&path).unwrap(),
                original,
                "file untouched on refusal"
            );
            assert!(!dir.join("probe.jpg.blik-tmp").exists());
        }

        #[test]
        fn jpeg_lossy_fallback_carries_exif_and_keeps_mtime() {
            let dir = scratch_dir("jpeg-odd-exif");
            let path = dir.join("probe.jpg");
            // Unaligned + Orientation 6: the re-encode must bake the EXIF rotation in, carry the
            // APP1 over, reset the tag to 1 and honor keep_mtime.
            let plain = synth_jpeg(100, 70, turbojpeg::Subsamp::Sub2x2);
            std::fs::write(&path, with_exif(&plain, 6)).unwrap();
            let old = filetime::FileTime::from_unix_time(1_600_000_000, 0);
            filetime::set_file_mtime(&path, old).unwrap();
            let confirmed = EditOptions {
                allow_lossy: true,
                ..EditOptions::new(true)
            };
            done(write_transform(&path, EditOp::RotateCW, 0, &confirmed));
            let out = std::fs::read(&path).unwrap();
            assert_eq!(
                crate::exif::read_orientation_bytes(&out),
                Some(1),
                "EXIF APP1 carried over with Orientation reset to 1"
            );
            // Orientation 6 (rot90 to upright) + CW = rot180 of the stored pixels.
            let expect = image::imageops::rotate180(&decode(&plain));
            assert!(max_diff(&decode(&out), &expect) <= 24);
            let kept =
                filetime::FileTime::from_last_modification_time(&std::fs::metadata(&path).unwrap());
            assert_eq!(kept, old, "keep_mtime applies to the lossy path too");
        }
    }
}
