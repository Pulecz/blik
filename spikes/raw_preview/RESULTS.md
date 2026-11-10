# S7 - raw_preview: RESULTS

**Verdict: PASS (2026-11-10)** for reader C, blik's own walk: it finds the largest embedded JPEG
in all 9 files and all 9 turned copies (the largest any reader found, every time) and reads the
orientation right on all 18 (1 on the files, 6 on the copies), in 0.1-4.9 ms a file, with no new
crate. LibRaw finds 8 of 9 and, on CR3, only the 1620 x 1080 preview; rawler finds 5 of 9 usable
and brings 131 crates. D-288 takes the walk for T-053.

The measures were the plan's (found, size, orientation, ms, license, crates); the bars above (every
file, the largest found by any reader, every orientation, under 10 ms, no new crate) are this
file's reading of them, written after the run.

## Where and how
2026-11-10 23:53, desktop (Ryzen 9 9950X3D), the box free (`marker.py`); LibRaw 0.22.3, rawler
0.8.0, release build; the owner's encoder paused. Log: `results/2026-11-10-public-raw.log`. One
fix during the spike: the walk took the orientation of the IFD chain's later IFDs too, so a turned
RAF read IFD1's 1 (its JPEG's EXIF); the next IFD is never IFD0 now (both runs in this session,
the log is the second).

## Numbers (the files; the turned copies give the same sizes and times)
| file (camera) | libraw | rawler | walk | walk ms | walk path |
|---|---|---|---|---|---|
| ARW (Sony ILCE-7M5, 2025) | not opened (-2, unsupported) | unknown camera | 4608 x 3072 | 0.7 | TIFF walk |
| CR2 (Canon EOS Kiss F) | 1936 x 1288 | 1936 x 1288 (5.9 ms) | 1936 x 1288 | 0.1 | TIFF walk |
| CR3 (Canon EOS R6 Mark III, CRAW) | 1620 x 1080 | 4320 x 2880 (21.8 ms) | 4320 x 2880 | 2.0 | CMT1 + scan |
| DNG (Pentax K-r) | 4288 x 2848 | 4288 x 2848 (33.3 ms) | 4288 x 2848 | 0.5 | TIFF walk |
| NEF (Nikon Z fc) | 5568 x 3712 | 5568 x 3712 (40.6 ms) | 5568 x 3712 | 0.9 | TIFF walk |
| ORF (OM System OM-5 Mark II) | 3200 x 2400 | no preview | 3200 x 2400 | 4.9 | TIFF walk + scan |
| PEF (Pentax K-r) | 4288 x 2848 | 640 x 424 | 4288 x 2848 | 0.4 | TIFF walk |
| RAF (Fujifilm X-T30 III) | 4416 x 2944 | 4416 x 2944 (48.6 ms) | 4416 x 2944 | 1.6 | RAF header |
| RW2 (Panasonic DC-FZ83, 2026) | 1920 x 1440 | unknown camera | 1920 x 1440 | 0.2 | TIFF walk (JpgFromRaw) |

- **Orientation:** libraw 8 of 8 opened right (1 / 6), rawler 7 of 7 opened, walk 18 of 18.
- **Time to the JPEG bytes:** libraw 0.1-0.5 ms, walk 0.1-4.9 ms (the scan reads all of the 18 MB
  ORF); rawler's times include its own JPEG decode (5.9-48.6 ms). The image crate's decode of the
  found JPEG: 5-48 ms (RAF's 4416 x 2944 the longest); blik decodes JPEG through libjpeg-turbo.
- **Licenses and crates:** LibRaw LGPL-2.1 or CDDL-1.0, a system library (Arch extra), a C shim
  for the two fields its C API has no getter for (`sizes.flip`, `thumbs_list`); rawler LGPL-2.1,
  131 crates in its tree (rayon, serde, toml, chrono, libflate, memmap2, ...); walk none.

## Reading
- rawler decodes only the cameras its database knows: two of the nine (a 2025 Sony, a 2026
  Panasonic) fail before any preview, and its ORF and PEF previews are missing or small. A viewer
  that only wants the embedded JPEG does not need the database.
- LibRaw is fast and complete for the cameras it knows, but a library release behind the newest
  cameras (the Sony), and its CR3 thumbnail list stops at the 1620 px preview.
- The walk needs no camera list: the containers are TIFF (eight of the nine, ORF's and RW2's
  variants included), RAF's header, or ISO-BMFF (CR3), and the scan finds what the tables do not
  name (ORF's preview in its maker note, CR3's full-size JPEG track). Its risk is a format whose
  biggest JPEG is not a preview; the largest-JPEG rule and the refusal of lossless JPEGs held on
  all nine.
