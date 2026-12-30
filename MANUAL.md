# blik - the manual

blik shows pictures and videos, sorts them into folders by single keys, and stays out of the way.
Everything has a key; the mouse works too and is never required.

`?` (or F1) lists every key of what is on screen. `:` finds every command by name. `Ctrl+,` opens the settings. They stand in
one file, `config.toml`, with any key and any colour beside them (chapter 14).

1. [Start](#1-start)
2. [Looking at a picture](#2-looking-at-a-picture)
3. [Moving through a folder](#3-moving-through-a-folder)
4. [The grid](#4-the-grid)
5. [The folder tree](#5-the-folder-tree)
6. [Sorting into folders: marks, targets, trash, undo](#6-sorting-into-folders-marks-targets-trash-undo)
7. [Changing files and making copies](#7-changing-files-and-making-copies)
8. [Order, filter, finding a file](#8-order-filter-finding-a-file)
9. [Compare](#9-compare)
10. [Slideshow and collage](#10-slideshow-and-collage)
11. [Videos and video tiles](#11-videos-and-video-tiles)
12. [Comic books, RAW, pictures from the web](#12-comic-books-raw-pictures-from-the-web)
13. [How it looks: bars, themes, colours](#13-how-it-looks-bars-themes-colours)
14. [The settings and the config file](#14-the-settings-and-the-config-file)
15. [Every setting](#15-every-setting)
16. [Every command and its keys](#16-every-command-and-its-keys)
17. [The command line](#17-the-command-line)
18. [Driving blik from a script](#18-driving-blik-from-a-script)
19. [Files blik writes](#19-files-blik-writes)
20. [The Windows version](#20-the-windows-version)
21. [The macOS version](#21-the-macos-version)

## 1. Start

| you type | blik opens |
|---|---|
| `blik photo.jpg` | that picture, with its folder around it |
| `blik ~/pictures` | the folder, at the picture you last had there |
| `blik a.jpg b.png c.mp4` | these files as a list, in this order |
| `blik` | the last folder at the last picture |
| `blik --grid ~/pictures` | the folder as thumbnails |
| `blik -r ~/pictures` | the folder with all its subfolders |
| `blik --single photo.jpg` | that one picture, no folder read |
| `blik -- *` | everything here, also a file whose name begins with `-` |

A name that begins with `-` and stands in this folder is never taken for an option: blik stops and says so.
Put `--` before the names, or `./` before that one.

The named file always opens, whatever its extension: blik reads the format from the content. A
folder can also be dropped onto the window, or picked with ctrl+shift+o (ctrl+o for a file). In the
file picker the path line is ready to type; the folders you had open lately stand at its side, and
ctrl+o shows the highlighted picture with its size and date at the right (in a window at least 900
pixels wide).

The first start without a config file asks once which bars you want around the picture (1 to 4) and
which cat is blik's icon (5 to 7); Enter keeps both. F10 shows the menu bar at any time. Every
action has a row in it, with its key beside it; where it cannot act now the row is grey, and the
pointer on it shows why.

q quits, Esc too. Inside a mode (compare, the collage, crop) Esc only leaves that mode. While files are
being written blik closes when that is done. An export or a new video can take long: a second q ends the
export after the pictures it has begun, and stops the video; nothing half done is left.

**Formats:** JPEG, PNG, GIF, WebP, SVG, BMP, TIFF, JPEG XL, HEIC, AVIF, the previews inside camera
RAWs, comic archives, and videos through libmpv. `blik --version` names the parts a build has.

**The icon** comes in three kinds: `blik`, a cat with two open eyes, `blik-wink` and `blik-one-eye`.
The first start asks for one, and View, Icon changes it at any time. On Linux blik writes a menu
entry of your own for it, `~/.local/share/applications/blik.desktop`, which goes before the
package's; the first cat needs none, so picking it again takes that file away. If you had an entry
of your own there, only its `Icon=` line changes. `update-desktop-database` (package
desktop-file-utils) has to be there: it keeps blik under "Open with". Some desktops show the new one
only after the next login. On Windows the window takes it; for the icon of a shortcut: Properties,
Change Icon.

## 2. Looking at a picture

- **Zoom:** + and -, or the wheel at the pointer. One press is x1.5, a held key and the wheel go in
  smaller steps, up to 20 screen pixels per picture pixel. Drag moves the picture, shift+arrows too.
  f fits it to the window again.
- **Scale:** 0 steps through fit, 100 %, the width, the height, fill; shift+0 steps back.
- **Turn the view:** r and shift+r. The file does not change (chapter 7 has the keys that do).
- **Animations:** p pauses, `,` and `.` step one frame.
- **Smoothing:** n steps auto, sharp pixels, smooth.
- **Fullscreen:** F11.
- **A tall strip** (a screenshot of a page, a webtoon) opens fitted to the width, at its top. The
  wheel and space scroll it; past its end comes the next picture.

**Information.** i shows a panel: the name and the folder, when and with what the picture was taken, its
size and how large it is shown, a histogram and the main colours. i again hides it. The file's own date
stands there only when the picture says nothing of when it was taken. `[info]` picks what it tells, and
`shows = "short"` a shorter one, `"both"` the short one first and the full one on the next i.

**The loupe.** shift+z shows the pixels around the pointer, each 16 screen pixels wide, with the
place and the colour in numbers. First as a panel at the top left, shift+z again as a lens beside
the pointer, once more off. It reads the picture itself, not the screen, so a zoom changes nothing
in it. `[view] loupe` keeps it to one of the two.

**Too dark to judge?** alt+4 makes the picture brighter, alt+3 darker; alt+2 gives it more contrast, alt+1 less; alt+0
puts it back. Only the screen changes: the file, the histogram and every copy stay as they are, and the next picture
starts without it. In compare all pictures get it. It works on videos too.

**Previews that change nothing on disk:** shift+f marks sharp edges green, blown highlights red and
crushed shadows blue. shift+l steps through your colour LUTs (`.cube` files in `luts/` beside the
config file).

**Colour.** A picture with a colour profile (Adobe RGB, Display P3) is converted for the screen.
`[view] colour_management = false`, or `colour_management_toggle` in `:`, shows it as stored.

Colours past sRGB are cut to it, unless the screen can show them. While the screen is in HDR
(`swaymsg output DP-1 hdr on`), the picture view and compare show them whole; i then says `Display P3, wide`.
`[view] wide_colour = "on"` does the same on a wide screen without HDR, which sway does not tell to
programs; `"off"` never does. It needs Wayland, sway 1.12 or newer with its Vulkan renderer
(`WLR_RENDERER=vulkan`) and `[perf] renderer = "glow"`. A comparison, a collage, a spread, tiles,
the grid, a slideshow with a fade and a LUT preview stay in sRGB.

**HDR.** While the screen is in HDR, an HDR video or photo (PQ, HLG) alone in the window has its real
brightness; blik's own buttons and texts stay as bright as they are. i says `HDR`, or `-> SDR` when the
video is squeezed for a screen without HDR. blik never switches the screen; in sway that is
`swaymsg output DP-1 hdr on`. `[view] hdr = "off"` squeezes always. It needs what wide colours need.
Highlights brighter than your screen are cut by the screen. To squeeze them instead, tell mpv what it can
do, in `~/.config/blik/mpv/mpv.conf`: `target-peak=455`, with your screen's number of nits. For an HDR video
blik turns on mpv's `scale-antiring`, or bright edges would have black lines; a value of your own stays.
On macOS (14 or newer) this is for videos only, on any screen that can go past white; nothing has to be switched on.

A picture that cannot be read says why, with two buttons: read it again (F5) and what is known about
the file (i). c copies the error.

## 3. Moving through a folder

Right, l, j, space or a left click go to the next picture; left, h, k, backspace or a right click to
the one before. g or Home is the first, shift+g or End the last. A held key riffles as fast as
pictures can be shown and never skips one unseen.

**The menu.** ctrl + right click on a picture opens a menu: mark, move and copy to your targets by
their folders' names or to a folder you choose, edit, open with, information, trash. With marked
pictures its move, copy and trash rows act on those and say how many. With `[mouse]
click_navigates = false` a right click alone opens it, and on a video a right click always does.

**The strip.** Move the pointer near a picture's bottom edge and a strip comes up: previous, the
slideshow, next, a band, the slideshow's seconds. The band is the folder: it is filled up to where
you are, a press or a drag goes to that place, and a plate shows the picture there before you let
go. The wheel over the seconds changes them; while the slideshow runs they count down what is left. The
strip goes 2 seconds after the pointer stops. On a page or a tall picture that is read down the band
fills with the reading, and a double page shows both its numbers.
`[view] picture_strip = false` turns it off; `strip_neighbour_preview = true` shows the plate over
`<` and `>` too.

**The end of a folder.** Next on the last picture puts up a card: "Last of 340. Press right again
for rocks, 214 pictures." The same key again goes on to that folder, the next one beside this that
holds anything to show. Previous on the first picture does the same backwards. Holding the key, or
tapping it fast, never leaves the folder, and any other key takes the card away. `[view] list_end`
is `"folder"`, `"first"` (go round to the first picture) or `"stop"`.

**The folder is live.** A picture another program saves into it joins the list, a deleted one
leaves. Folders on a network mount cannot be watched; blik says so when it opens one.

**The view of each picture:** every picture opens fitted. `[view] remember = "session"` gives a
picture its zoom and place back when you return to it.

## 4. The grid

Enter turns the picture into a grid of thumbnails and back. The arrows move the cursor, PageUp and
PageDown a page, + and - (or ctrl+wheel) change the size of the cells. Every key for sorting files
works here too, on the marked pictures or else on the one under the cursor.

With the mouse: a click selects, a double click opens, a right click marks, shift+click marks
everything between, ctrl + right click opens the menu of chapter 3. Drag a cell onto a folder in the
tree to move it there, with shift to copy.

A video shows one of its frames; the one under the cursor flips through six (`[grid]
video_slideshow`). A comic book shows its first page. A star and a number in the corner is the
rating from an XMP file beside the picture.

**The views.** The toolbar begins with four buttons, picture, grid, rows and details; the View menu has
them too. In a narrow window they are one button with a list.

- **Grid:** all cells have the shape of the folder's pictures.
- **Rows:** every picture has its own shape and the rows are filled to the edge. A folder whose pictures all have one
  shape looks the same in both; with upright and wide ones mixed, the grid leaves empty sides and rows do not.
- **Details:** a line for each file with a small picture, its name, type, size in pixels, size, date and
  rating. A click on a heading sorts by it, a second click turns the order round. + and - change the
  height of the lines. blik reads the files while this view is open, those on screen first; an order by
  pixels, size or date reads all of them once and counts at the bottom. The date is when the picture was
  taken, without EXIF the file's. A narrow window shows fewer columns.

blik starts with the view you picked last. A line `[grid] shape = "folder"`, `"rows"` or `"details"` in
the config fixes the first one, and `[session] resume = false` remembers none.

**Only pictures, only videos.** In a folder with both, the toolbar has all / pictures / videos. It writes
the kind into the filter of ctrl+f; its other words stay.

**Names.** shift+n writes the names under the pictures and takes them away again; `[grid] names =
true` starts with them. `[grid] name_format` says what stands there, for example `"{name} {size}"` or
`"{date} {time}"`. `{name}` is the whole file name, `{ext}` its ending alone, `{dims}` the size in
pixels; date and time are when the picture was taken, without EXIF the file's.

**Bursts.** Three or more pictures taken at most a second after each other are joined by an amber
line, and a plate on the first has their number (`[grid] burst_gap_s` widens the second, up to 10).
Without EXIF the file's time counts. That is a guess, so the line is dashed and the plate says "by
file time". Files that were copied or downloaded get no line: more than 50 in a row, more than ten
written in a second, or a folder with nothing else in it. Bursts show in the order by name and by time.

A click on the plate puts the burst into one cell, alt+g does it with all of them; a click, Enter or
alt+g opens them again. A folded cell shows one of the pictures, and every key acts on that one
alone. The plate says how many of the others are marked.

To keep two of twelve: m on the two, ctrl+g to swap the marks inside the burst, then 1 moves the
other ten to the first target. ctrl+g works over a picture too. `[grid] bursts` is `"line"`,
`"folded"` (one cell each from the start) or `"off"`.

**The line below** has the place in the folder, the name, the marked pictures with their size, and
at the right the order and the cells' size. In the minimal mode and in full screen it comes only
while something is marked. `[grid] line = false` takes it away.

## 5. The folder tree

t shows the tree at the left, each folder read when you open it. Tab moves the keyboard between the
tree and the pictures. The top has the open folder, how many pictures it has and where it lies.

Where the tree starts is `[tree] start`:

- `"places"`: the place that holds the open folder comes first, open: Pictures, Home, or its disk. Every
  other place is one row below. The last one, Computer, has every folder of the machine.
- `"root"`: one tree from /.
- `"folder"`: only the folders beside the open one. A click on the line at the top, or h, goes up; l goes
  into a folder. The targets are rows at the bottom.

An arrow stands where a folder has folders in it, a number where it has pictures. A disk has a mark of
its own and no number. With `[tree] count_below = true` a closed folder without pictures says how many
lie below it, for example "128 below"; that reads every folder below, which is slow on a network disk.

In the tree: j and k move, l opens a branch, h closes it, Enter loads the folder, shift+Enter loads
it with its subfolders (blik goes on while it reads a large one, Esc stops that), n makes a new folder,
`.` shows the hidden ones, c the counts, r the folders
you had open lately (ctrl+r from anywhere; 1 to 9 opens one). A right click on a folder has the same as a menu, with
your nine targets and the folder each holds now: a click on one gives it this folder instead.

**A digit in the tree** makes that folder the target of that digit (chapter 6). The digit then stands
on the folder's row.

## 6. Sorting into folders: marks, targets, trash, undo

1. Name your target folders: under `[targets]` in the config file, or press a digit on a folder in
   the tree.
2. Press c. The digits are locked until then, so a slip moves nothing; a plate says CULL ARMED.
3. 1 to 9 move the shown picture to that folder, shift+1 to shift+9 copy it. The next picture comes
   by itself.

Delete puts a picture in the trash. shift+Delete deletes it for good: **it is the one key without
undo.**

**Marks.** m marks a picture. With pictures marked, every key above acts on all of them. shift+m
clears the marks, alt+shift+m marks from the last marked one to here, ctrl+shift+m inverts them,
ctrl+g swaps them inside one burst (chapter 4).

**Undo.** u undoes the last action, and the one before that, up to 100 back; shift+u does it again.
A move, a copy, the trash, a crop and a rename are all undone the same way.

Nothing is ever overwritten: a file of the same name at the target gets a number. Files that belong
to a picture travel with it: the RAW of a pair, `photo.jpg.xmp`, `photo.json` (`[cull]
companion_exts`), and get the same number, so they still belong to it there. A move to another drive
runs in the background while you go on.

Undo takes from the trash only the very file blik put there. When the trash was emptied since, it says
so and leaves your folder as it is.

Targets set in the tree are kept only when you say so: on quitting, blik asks Save, Forget or Stay.

## 7. Changing files and making copies

**These change the file:**

| key | what it does |
|---|---|
| alt+r, alt+shift+r | turn it right, left |
| alt+h, alt+v | flip it left to right, upside down |
| alt+c | crop: drag a frame, Enter writes, Esc cancels |
| F2 | rename by capture date (`[organize] rename_pattern`): the old name over the new one; Enter does it |

A JPEG is turned and cropped without loss. One whose size does not allow it says so first, and the
same key again saves it anew at quality 95. PNG is always exact. WebP, AVIF and HEIC are refused,
because each save would cost quality. u gives the file back byte for byte.

A picture that is a link: the file it leads to changes, the link stays, and blik says in which folder
that file lies.

**The crop.** Drag a frame; a drag inside moves it, its corners and sides resize it. shift snaps to
common shapes, ctrl to a square, alt grows it from the middle. The line at the bottom says what the
file will be: its size, its shape and where it starts. Pressed before the picture is there, alt+c
starts by itself when it comes; Esc ends that wait.

**These write copies** into an `export` folder beside the picture and leave the original alone:

| key or command | what it writes |
|---|---|
| alt+s, alt+shift+s | a smaller copy; the second asks for the size |
| alt+x | another format, from a list: j JPEG, p PNG, w WebP, shift+w lossless WebP, a AVIF, or a click |
| `optimize_marked` | the same pixels in fewer bytes |
| `strip_marked` | without metadata |
| `orient_marked` | turned upright by the camera's tag |
| `recompress_marked` | a JPEG as JPEG XL, reversible to the last byte |
| ctrl+s | a copy where you say |

`datefolders_marked` moves the marked into date folders. The commands without a key are in `:`, and
all of them work on the command line on whole folders (chapter 17).

**Other programs.** o lists the programs that open pictures, e runs the first of your own
(`[open_with]`). blik shows the file again when that program saves it. ctrl+c copies the picture,
ctrl+shift+c its path.

## 8. Order, filter, finding a file

- shift+o steps through: the list's own order, the sharpest first, by colour, by capture time. In
  the time order a pause of 3 seconds starts a new group, and ctrl+right and ctrl+left go from group
  to group.
- alt+m marks every picture less sharp than the shown one. alt+d marks all but the sharpest of each
  set of near duplicates.
- `:` and a piece of a file's name goes to that file; `:` and a number goes to that place.

The order a folder opens in is `[view] sort`.

**The filter.** ctrl+f opens its bar over the grid or the picture: five stars, five colour labels,
pictures, videos, the marked ones, and a line to type in. Icons and typed words are one filter: a
click on the third star writes `rating:>=3` into the line. The bar says how many are shown, of how
many. While the line is typed in, a click on an icon leaves the keyboard there, so the next word can
follow. Enter keeps the filter and gives the keys back, Esc puts back what was there before, ctrl+f
once more (or the x) shows all again. alt+f asks for one star more without opening anything, and
after five stars for all.

Words beside each other must all be true. Text that is no word below is looked for in the file's
name. A list under the line offers the words while you type; the arrows and Enter, or Tab, take one.

| Word | Shows |
|---|---|
| `coast`, `"two words"` | the name has it |
| `rating:>=3`, `rating:2..4` | stars, 0 to 5 |
| `label:red`, `label:red\|blue` | the colour label |
| `kind:raw` | picture, video, raw, gif, screenshot or book |
| `date:2026-10`, `date:2024..2026`, `date:7d` | the day it was taken, without EXIF the file's; 7d: the last 7 days |
| `size:>5mb` | the size on the disk |
| `res:>=1080` | the smaller side in pixels |
| `orient:portrait` | portrait, landscape or square |
| `format:png` | the file type |
| `subs:en`, `subs:german\|fr` | a video with subtitles in that language, in the file or in one beside it |
| `audio:ja` | a video with a sound track in that language |
| `path:2024` | the text anywhere in the path |
| `marked:yes`, `marked:no` | the marks |
| `has:label`, `no:rating` | it has any, it has none |
| `-WORD` | not: `-kind:screenshot` |
| `a\|b` | either one |

**Languages.** `subs:` and `audio:` take a code (`en`, `eng`) or the English name; `pt` finds Brazilian
Portuguese too, `pt-br` only that. `any` and `none` ask whether there is one at all, `und` finds a track
that does not say its language, `unread` a video blik could not read. A file beside `clip.mkv` counts when
it begins with its name: `clip.srt`, `clip.en.srt`, `clip.en.forced.srt`. blik opens every video of the
folder once for this, with `ffprobe` (from the package ffmpeg); a video stays in the list until it is
read, and the bar counts down.

A word blik cannot read filters nothing, and the bar says why. Ratings and labels come from XMP files
beside the pictures; blik reads them and never writes them. A picture in full screen keeps the whole
screen: there the bar shows only while you type.

## 9. Compare

d puts two pictures side by side: the shown one stays as the reference, the next one is the active
pane, and next and previous riffle through that pane. Zoom and pan go together. The keys for sorting
act on the active picture only, so Delete throws away the worse one and the next slides in.

**Hold b** to see the other picture in the same place, at the same zoom; let go and the first is back.
You look at one spot and see what changes.

x swaps the panes, shift+x makes the active one the reference, v puts them above each other, shift+d
lets each have its own zoom, z links by the same pixel size instead of the same part. a keeps the
active picture as another pane (up to four), shift+a drops it, ctrl+tab goes to the next pane. d or
Esc ends it. The toolbar has a button for each while you compare (chapter 13).

The strip under each pane has the name, the pixels, the size and the date. The active one stands
under a blue line; a plus stands behind what is larger than in the other picture. Two marked
pictures open as the pair. `blik --compare-pairs A1 B1 A2 B2` goes through pairs.

## 10. Slideshow and collage

s starts and stops the slideshow, `[` and `]` make it slower and faster, shift+s shuffles, p pauses.
A thin line at the bottom fills as the time runs. In a comic book an amber line over it shows how far
you are in the book. `[view]` has the seconds, the fade and what happens at the end.

**It reads what is longer than the window:** a tall strip, and a comic's page at the scale "the width".
Every 2.5 seconds it goes down by three quarters of the window, or in even motion with `[view]
slideshow_scroll = "smooth"`. The last screen stays as long as a picture that fits, then the next one
comes. `[` and `]` change the time that runs at that moment: the screen's or the page's. Scroll by hand
and the screen's time starts anew.

w shows several pictures on one page. The arrows move the cursor, space and backspace turn the page,
+ and - change how many, v the layout (rows, grid, columns, one large), Enter shows one full size. s
in the collage is a slideshow of pages, or of one picture at a time (r switches). Videos play in
their places. The toolbar has these as buttons while the collage is open.

## 11. Videos and video tiles

A video is a file of the list like any other. It plays in blik's window through libmpv, with mpv's
keys: arrows seek, space pauses, m mutes, 9 and 0 or the wheel set the volume, `[` and `]` the speed.
blik keeps `<` and `>` (the previous and next file), Delete, the digits, ctrl+m to mark, i, w, Enter
and `:`. At its end comes the next file; after the last one blik quits, as mpv does (`[video]
at_end = "stay"` keeps the last frame).

A video that cannot play says why, by its name. The keys are the viewer's there, so the arrows go on; a
slideshow, a collage and a list that runs by itself go on alone. A tile writes the reason in its middle
and plays its next file, and a clip screen runs without that clip.

A video has the strip a picture has. It shows while the pointer moves near the window's bottom: previous,
back, pause, forward, next, the time (press or drag to seek; the plate over it shows the frame there and
names the chapter, the marks are where chapters start), the sound with its slider, fullscreen.
While it is hidden a thin line shows how far the video is (`[video] progress`). `[view] strip_height` makes the
strip higher. The wheel over the video, 9 and 0 raise the slider for 2 seconds.

mpv's own configuration for blik lives in `~/.config/blik/mpv/` (`mpv.conf`, `input.conf`,
`scripts/`). Its scripts do not run under the strip. `[video] single_ui = "uosc"` runs them and gives a
video mpv's own controls, or uosc's when uosc is there; until the config names `single_ui`, a blik that
finds scripts says so at the first video.

A video file never makes blik open another file or an address. A Matroska film whose chapters lie in
other files needs `access-references=yes` in blik's `mpv.conf`.

Without a graphics card, in a virtual machine for one, videos are scaled the fast way and look a little softer; `scale=lanczos`
in that `mpv.conf` brings the finer way back, which can show black on Debian 13 and Ubuntu 26.04.

`1x` is the speed: the wheel over it changes it by a tenth, a click goes back to 1x. Four buttons open a
list: the audio tracks, the subtitles, the files, and more. More has the chapters, video tracks,
editions and audio devices, "loop this file", "loop the list" and "shuffle what comes next" (what
follows a video's end, until blik closes; `<` and `>` keep the list's order), and whatever the strip has
no room for. "load a file ..." takes an audio or a subtitle file from the disk. Up, Down and Enter pick
a line, Esc or a press outside closes the list; letters filter the files and the chapters.

alt+x opens the video tools: c cuts the part between mpv's A and B marks fast, shift+c exactly, w
saves it as an animated WebP, g as a GIF, r and shift+r turn the video, m changes MKV to MP4 and
back, a makes a copy without sound, s a sheet of 16 frames. Each writes a new file beside the video. q while one
runs waits for the new video; q again stops it, and nothing of it stays.

**Tiles.** shift+w plays the marked videos side by side in one window, or without marks the ones
from the shown one on; `blik --tiles FILES` does it from the start. Each tile is a player of its own.

| in the tiles | |
|---|---|
| Tab, alt+arrows | another tile gets the keys |
| alt+shift+arrows | move the tile |
| alt+enter, a double click | the tile fills the window, and back |
| alt+l | the next layout: a grid, the second in the middle, the best fit, a mosaic |
| alt+PageUp and alt+PageDown, alt+wheel | fewer tiles, larger; more again |
| alt+] and alt+[ | the tile larger, smaller |
| alt+p | pause or play all |
| alt+a | sound from all, or from the one with the keys |
| alt+o | reorder: click the tiles in their new order |
| q, alt+q | close the tile, close all |

**Fewer tiles at a time.** With twelve tiles open, alt+PageUp shows the first 8, then 6, 4, 3 and 2; alt+PageDown
goes back, up to all. The others are paused and muted meanwhile and go on where they were. alt+o puts the ones you
want to the front. `mosaic` is the layout without black between the tiles: each keeps its own shape and none is cut,
the first ones are the large ones.

A strip at a tile's bottom has previous, back, pause, forward, next, the time (press or drag to
seek) and the sound, whose slider rises under the pointer, and for 2 seconds after the wheel over the
tile, 9 or 0. Buttons at its top right show while the pointer moves over it. The bar with what acts on
all tiles comes when the pointer is at the window's bottom edge. `[video] tiles_bar` puts it at the top,
the left or the right; `:` and "tiles bar" moves it for the moment.

**Clip screens.** `blik --clip-screens FILE` compares encodes: each line of the file is a path, a tab
and a label, a blank line starts the next screen. PageDown and PageUp change the screen, y picks the
tile with the keys, = says there is no visible difference; `--clip-picks FILE` writes the picks down.
Play, pause, `.` `,`, the arrows and the speed keys act on every clip at once, by frame number.

**Whole videos in step.** With `--clips-by-time` the clips may be copies of one video in other frame
rates, sizes and lengths: every one shows the moment the first one (the reference) shows. A step is one
picture of the reference; a copy that ends first stays on its last picture. A line of the list may end
with a tab and a number of seconds, for a copy that starts later or earlier: with `2.5` it shows what
lies 2.5 seconds further in its file. `--clips-by-time=60` begins a minute in.

## 12. Comic books, RAW, pictures from the web

**Comic books** (`.cbz`, `.cbr`, `.cbt`, `.cb7`) open like folders: Enter on one shows its pages,
alt+Up goes back. A scale you choose holds for the whole book; at the scale "the width" a page
starts at its top, and the wheel and space go down it, then to the next one. b shows two pages at
once, shift+b shifts the pairing by one page, alt+b reads right to left (a book that says it is a
manga does so by itself). Pages are for viewing only; the book as a file is moved and trashed like a
picture.

**RAW** files show the preview the camera stored in them. A RAW beside its JPEG belongs to that JPEG
and moves with it.

**From the web:** `blik https://host/a.jpg` shows a picture and never writes it to disk. When
an `https` server sends it on to an address without encryption, blik says so and does not follow.
The redirects of videos are libmpv's; it follows them.

**Logins for the web,** and who can see them:
- `https://user:password@host/...`: the whole address, with the password, can be read in the list of
  running programs (`ps`) as long as blik runs. blik's own window and messages show only the server.
- `--http-header-fields`: on Linux blik overwrites them in that list as soon as it has read them, a
  few milliseconds after the start. A program that hands them over the control socket (chapter 18)
  never shows them there.
- The log of `--log-file` is libmpv's: a password in an address stands in it, the header fields do
  not. Only you can read the file; look into it before you send it to somebody.
- A subtitle or sound file from the web, added to a video of your own computer, is asked for without them.
- The header fields go to one server only. With mpv before 0.42 and ffmpeg before 8.1 (Debian 13,
  Ubuntu 26.04) that server can send a video on to another one, which then gets them too.

**Near-duplicate and damage reports, contact sheets, PDF:** chapter 17.

## 13. How it looks: bars, themes, colours

`[ui] chrome` is `"minimal"` (nothing around the picture), `"menus"`, `"toolbar"` or `"full"` (both).
The grid, compare and the collage have buttons of their own on it. In the grid: the cells' size,
names, order, filter, marks, Move to. While you compare: swap, stacked, zoom together, more or fewer
panes, and "hold: the other one", which shows the other picture in the same place as long as you keep
the button pressed. In the collage: the layout, how many pictures, the pages, the slideshow. A narrow
window drops the words first and then takes a second row.
View > Bars switches for now. In fullscreen the bars hide.

Four themes come with blik: dark, black (for OLED screens), grey (a neutral #606060 around the
picture, for judging colour) and high-contrast. `:` and "theme" switches for now; `[ui] theme`
keeps one.

**Your own theme:**

1. `blik theme grey > ~/.config/blik/themes/mine.toml`
2. Change the colours in it. Every role of the table below has to be there.
3. `:` and "theme: mine" shows it. Pick it again after an edit; blik need not restart.
4. `[ui] theme = "mine"` starts with it.

One colour alone: Settings, Look, Single colours. In the config file it goes under `[colors]`, over any theme:

| role | what it colours |
|---|---|
| `background` | around the picture |
| `grid_background` | the grid |
| `panel_background` | the tree, the bars and every plate |
| `accent` | the cursor, and what has the keyboard |
| `mark` | marked pictures and the targets |
| `alert` | a failure or a refusal |
| `text` | words on a plate or a panel |
| `dim_text` | a line in the middle of an empty canvas |
| `faint_text` | second lines, and the tree without the keyboard |
| `ok` | the slideshow's plate |
| `armed` | the CULL ARMED plate |
| `tree_other_fs` | the mark of a folder on another disk |
| `tree_unreadable` | a folder that cannot be read |
| `tree_gone` | a recent folder that is gone |
| `tree_cursor_idle` | the tree's cursor without the keyboard |

## 14. The settings and the config file

**The settings window:** `Ctrl+,`, or Edit > Settings in the menu. Pages at the left, a page's settings at the right.

- **A change shows at once** behind the window. `Save` (`Ctrl+S`) writes all of them into `config.toml` and closes. `Cancel`
  puts everything back as it was. So does `Esc`: with changes that are not saved it first says how many there are, and a
  second `Esc` takes them back.
- **A letter searches** over all pages: names, sentences, choices, and the names in the file.
- **By keys:** Tab goes from part to part, Up and Down over pages and rows, Right from the pages to the rows. On a row Left
  and Right go one step, Enter opens a list or a text, a digit begins a number.
- **Marks:** a blue dot is a change that is not saved. A yellow arrow is not blik's default; a click on it, or `Delete`, gives
  the default back. "next start": blik reads this one only when it starts.
- **"Only what I changed"** beside the search shows every setting that is not blik's default, from all pages.
- **Defaults of this page** and **All defaults** are changes like any other. Your keys, folders, colours and programs stay.
- **Keys, single colours, the folders behind 1 to 9 and your own programs** each have an editor of their own. A click on their
  row, or Enter, opens it in the page's place; the arrow at its top, or `Esc`, leads back. What you change there is a change
  like any other: it shows at once, and `Save` writes it.

**Single colours** (Look): a click on a colour opens three sliders, for the colour, its strength and its light. Or type
it as `#rrggbb`. blik says so when words get hard to read; it is your choice.

**All keys** (Keys and mouse): what a key does depends on what you see, so the picture, the grid, the folders and the
others have a list each. `+` behind a command waits for your key: press it. A key that has a command already is asked
about first. Click a key to change it or take it away. Letters search the commands. `Ctrl+V` cannot be a key: it only
ever pastes.

**Folders behind the keys 1 to 9** (Move and undo): type a folder or choose it from the list. A folder you gave a key in
the folder tree is shown too, and what you save here takes its place.

**Your programs** (Other programs): `e` starts the first one, `o` lists them all. Add one from the programs that say
they open pictures (Linux), or write it by hand: its name, and the words that start it with `{path}` for the picture. A
program gets the file itself or a copy. A click on a program opens it: `Up` and `Down` are there for its place, and
`Take it out`.

"Open the file" in each of the four opens `config.toml` in your text editor, once everything is saved; blik reads it
when it starts.

Only the changed values change in the file: your comments and your order of lines stay, and a setting at its default has no
line. Where a new line has no place, as in a table written in one line (`view = { sort = "size" }`), blik says so and leaves
the file alone.

**The file:** `blik init` writes `~/.config/blik/config.toml` with every setting at its default and an explanation
beside it. In that file `##` explains and `# ` is a setting that is off: delete those two characters
to turn it on, and those of its `[table]` line too. blik runs the same without the file.

A misspelled key, a value of the wrong kind or a key written twice stops the start and names the
line. A setting that an older blik had only warns.

Only the settings window changes this file, when you save. When an upgrade brings new defaults, they come as
`config.toml.new` beside it. `--config PATH` uses another file for one run, and `BLIK_CONFIG_HOME` another folder.

**Keys** are lines such as `"ctrl+d" = "trash"` under `[keys.viewer]`, `[keys.grid]`, `[keys.tree]`,
`[keys.compare]`, `[keys.collage]`, `[keys.video]` or `[keys.tiles]`. The command names are in chapter
16, and `"none"` frees a key. Press a key that does nothing and the status line shows how it is
written. On a video a freed key goes to mpv. Letters, digits and the signs , . ; : / ? ' \ ` | ! [ ] { } < > - = stand for
themselves, `+` is `plus`. Another sign is written as the key it is on: `#` on a US keyboard is `shift+3`. The settings window
writes these lines for you: there you only press the key.

**Targets** are lines such as `1 = "~/pictures/keep"` under `[targets]`.

**Programs** are lines under `[open_with]`: `gimp = ["gimp", "{path}"]` opens the file itself,
`gimp = { command = ["gimp", "{path}"], copy = true }` a copy named `photo (edit).jpg`, and `copy =
"png"` a PNG copy that becomes a JPEG again when the program closes. Keep `"{path}"` an argument of its own:
inside a text for a shell, a command in a file's name would run. The programs of the desktop's menu are
offered too, but for those that are among yours already or paste the name into such a text.

## 15. Every setting

### [view]
| key | default | what it does |
|---|---|---|
| `sort` | `"natural"` | the order of a folder: `"natural"` (img2 before img10), `"name"` (byte order), `"mtime"`, `"size"` |
| `sort_reverse` | `false` | that order backwards |
| `recursive` | `false` | a folder on the command line opens with its subfolders |
| `open_folder_recursive` | `true` | Open folder (ctrl+shift+o) takes the subfolders too |
| `slideshow_secs` | `4` | seconds a picture, 0.1 to 86400 |
| `slideshow_loop` | `true` | after the last comes the first; false stops there |
| `slideshow_order` | `"in-order"` | or `"shuffle"`: each picture once a round |
| `slideshow_transition` | `"none"` | or `"fade"` |
| `slideshow_fade_ms` | `500` | the fade's length, 50 to 10000 |
| `slideshow_step` | `0.5` | the seconds `[` and `]` add or take, 0.1 to 60 |
| `slideshow_scroll` | `"steps"` | how the slideshow reads a picture longer than the window: 75 % of the window at a time, or `"smooth"` in even motion |
| `slideshow_scroll_secs` | `2.5` | the seconds for 75 % of the window, 0.1 to 86400 |
| `slideshow_progress` | `"windowed"` | when the time line shows: `"windowed"`, `"fullscreen"`, `"always"`, `"never"` |
| `slideshow_progress_px` | `2` | its thickness, 1 to 20 |
| `slideshow_progress_color` | unset | its colour, `"#rrggbb"` or `"R,G,B"`; unset is white |
| `slideshow_hover_pause` | `false` | the slideshow waits while the pointer is over the window |
| `transparency` | `"checker"` | behind a see-through picture: squares, or `"background"` for the plain canvas |
| `fullscreen_fit` | `"fit"` | the scale F11 changes to: `"fit"`, `"actual"`, `"width"`, `"height"`, `"fill"` |
| `strip_detect` | `true` | a very tall picture opens fitted to the width and scrolls |
| `key_answers` | `true` | a key says in a word what it did, or that nothing changed; false keeps only warnings, questions and what was done to a file |
| `colour_management` | `true` | a picture's colour profile is converted for the screen |
| `wide_colour` | `"auto"` | colours past sRGB in the picture view and in compare: `"auto"` while the screen is in HDR, `"on"` always, `"off"` |
| `hdr` | `"auto"` | an HDR video or photo alone in the window has its real brightness: `"auto"` while the screen is in HDR, `"off"` |
| `picture_strip` | `true` | the strip at a picture's bottom (chapter 3) |
| `strip_height` | `32` | the strip's height in the window, 24 to 64; its buttons, icons, words and lists grow with it (a tile's stays 24) |
| `strip_neighbour_preview` | `false` | a plate over the strip's `<` and `>` with the picture each goes to |
| `list_end` | `"folder"` | next on the last picture, pressed twice: the next `"folder"`, the `"first"` picture, or `"stop"` |
| `loupe` | `"both"` | what shift+z steps through: `"both"`, `"panel"`, `"lens"` |
| `remember` | `"off"` | `"session"`: a picture you come back to has its zoom, place and turn again |

### [cull]
| key | default | what it does |
|---|---|---|
| `arm_on_start` | `false` | true: the digits move files from the start, without c |
| `companions` | `true` | files that belong to a picture travel with it |
| `companion_exts` | `["xmp", "txt", "json", "cr2", "cr3", "nef", "arw", "dng", "raf", "orf", "rw2", "pef", "srw"]` | which files those are |
| `group_gap_s` | `3` | a pause of more seconds starts a new group in the time order, 0 to 86400 |

### [tree]
| key | default | what it does |
|---|---|---|
| `start` | `"places"` | the first rows: `"places"`, `"root"` or `"folder"` (chapter 5) |
| `counts` | `true` | the number of pictures beside each folder on screen |
| `count_below` | `false` | a closed folder without pictures says how many lie below it |
| `show_hidden` | `false` | folders that start with a dot |
| `width` | `300` | the tree's width at the start, 160 to 2000 |
| `open_on_start` | `false` | the tree shows from the start |
| `recent` | `20` | how many opened folders the recent list keeps, 0 to 100; 0 keeps none |

### [grid]
| key | default | what it does |
|---|---|---|
| `cell` | `160` | a cell's longer side at the start, 96 to 512; the cells have the folder's shape |
| `shape` | `"folder"` | the view at every start; without this line it is the one picked last. `"folder"`: cells all alike by the folder's pictures, `"rows"`, each its own shape and every row filled, or `"details"`, a line for each file |
| `names` | `false` | names under the pictures from the start; `shift+n` switches them |
| `name_format` | `"{name}"` | what stands there: text with `{name}` `{ext}` `{size}` `{dims}` `{date}` `{time}` `{rating}` `{label}` |
| `line` | `true` | the line below the grid; the minimal mode and full screen show it only while something is marked |
| `bursts` | `"line"` | pictures taken right after each other: joined by a `"line"`, `"folded"` into one cell each, or `"off"` |
| `burst_gap_s` | `1` | the most seconds between two of them, 0 to 10 |
| `stars` | `true` | the rating from an XMP file in the cell's corner |
| `video_slideshow` | `"selected"` | which video flips through its frames: `"selected"`, `"hover"`, `"both"`, `"off"` |

### [info]
| key | default | what it does |
|---|---|---|
| `shows` | `"full"` | what i shows on a picture: `"full"`, `"short"`, or `"both"` in turn |
| `fields` | `["name", "index", "dims", "format", "size", "zoom", "rotation", "frame"]` | what the short panel tells |
| `full_fields` | `["name", "index", "path", "dims", "format", "colour", "size", "mtime", "zoom", "rotation", "frame", "camera", "lens", "exposure", "aperture", "iso", "focal", "taken", "rating", "label", "plugins"]` | what the full panel tells |
| `video_fields` | `["name", "index", "dims", "format", "size", "mtime", "time", "fps", "bitrate", "audio", "hwdec", "colour"]` | what the panel tells on a video |

### [collage]
| key | default | what it does |
|---|---|---|
| `count` | `6` | pictures on a page, 1 to 24 |
| `layouts` | `["justified", "grid", "masonry", "featured"]` | the layouts v steps through |
| `slideshow` | `"pages"` | or `"rolling"`: one picture changes at a time |

### [video]
| key | default | what it does |
|---|---|---|
| `at_end` | `"next"` | a video's end: the next file, or `"stay"` on the last frame |
| `single_ui` | `"blik"` | a single video's controls: the strip, or `"uosc"`, mpv's own and every mpv script (chapter 11) |
| `progress` | `"windowed"` | a thin line at a video's bottom edge while its strip is hidden, not in fullscreen (a tile counts as windowed); `"fullscreen"`, `"always"`, `"never"` |
| `hint` | `"once"` | mpv's keys on one line at the first video of a list; `"help"` shows them under `?` only |
| `tiles` | `6` | how many tiles open at most, 1 to 99; more files are dealt over them |
| `tiles_layout` | `"grid"` | or `"centre"`, `"best"`, `"mosaic"` |
| `tile_sound` | `"focused"` | whose sound plays: the tile with the keys, or `"all"` |
| `tile_focus` | `"pointer"` | the pointer moving into a tile gives it the keys; `"click"` needs a click |
| `tile_fill` | `"pause"` | what the others do while one tile fills the window; `"play"` lets them run |
| `tile_outline_secs` | `0` | the outline of the tile with the keys goes after this many seconds, at most 86400; 0 never |
| `tiles_bar` | `"bottom"` | where the tiles' bar is: `"bottom"`, `"top"`, `"left"`, `"right"`, `"off"` |
| `tiles_bar_hide_secs` | `3` | the bar goes this many seconds after the pointer leaves it, at most 86400, and waits while the pointer is on a tile's buttons; 0 keeps it, beside the tiles |
| `tiles_close_all_confirm` | `true` | closing every tile asks first |
| `clip_framedrop` | `"no"` | mpv's framedrop on clip screens; `"vo"` lets it skip late frames |
| `clip_back_frames_mib` | `512` | video memory for frames already shown on clip screens, in MiB, at most 1048576; 0 is none |

### [edit]
| key | default | what it does |
|---|---|---|
| `rotate_keeps_mtime` | `true` | a file that is turned keeps its date |
| `jpeg_lossy_fallback` | `true` | a JPEG that cannot be turned without loss is saved anew on a second press; false refuses |
| `jpeg_fallback_quality` | `95` | the quality of that save, 1 to 100 |
| `crop_aspect_ratios` | `["1:1", "4:3", "3:2", "16:9"]` | the shapes shift snaps a crop to |
| `crop_thirds` | `true` | lines at the thirds inside the crop's frame |
| `undo` | `"trash"` | where the original waits for undo: the trash, `"memory"`, or `"off"` for no undo of edits |
| `undo_memory_mb` | `512` | the memory `"memory"` may take, 1 to 65536 |

### [undo]
| key | default | what it does |
|---|---|---|
| `depth` | `100` | how many actions u goes back, 1 to 1000 |

### [batch]
| key | default | what it does |
|---|---|---|
| `shrink_size` | `2048` | the long edge of a smaller copy, 16 to 65535 |
| `jpeg_quality` | `85` | 1 to 100 |
| `avif_quality` | `70` | 1 to 100 |
| `webp_quality` | `80` | 1 to 100, for lossy WebP |
| `avif_speed` | `6` | 1 (slow, small) to 10 |
| `jobs` | `0` | pictures at once, at most 64; 0 is up to 4 |
| `metadata` | `"all"` | copies carry the picture's metadata; `"none"` leaves it out |
| `export_dir` | `""` | where copies go: `""` is an `export` folder beside the picture |

### [organize]
| key | default | what it does |
|---|---|---|
| `rename_pattern` | `"%Y%m%d_%H%M%S_{name}"` | the name F2 and `blik rename` give; also `{make}` `{model}` `{lens}` `{n}` `{genre}` |
| `folder_pattern` | `"%Y/%Y-%m-%d"` | the folders `blik datefolders` makes |

### [sheet]
| key | default | what it does |
|---|---|---|
| `theme` | `"dark"` | a contact sheet's colours: `"dark"`, `"light"`, `"print"` |
| `background` | unset | its page colour, over the theme |
| `ink` | unset | its words' colour, over the theme |

### [ui]
| key | default | what it does |
|---|---|---|
| `chrome` | `"minimal"` | the bars: `"minimal"`, `"menus"`, `"toolbar"`, `"full"` |
| `picker_path_line` | `true` | the file picker opens with its path line ready to type |
| `theme` | `"dark"` | `"dark"`, `"black"`, `"grey"`, `"high-contrast"`, or a file of yours in `themes/` |

### [mouse]
| key | default | what it does |
|---|---|---|
| `click_navigates` | `true` | a left click is next, a right click previous; false makes a double click zoom and a right click open the menu |

### [session]
| key | default | what it does |
|---|---|---|
| `resume` | `true` | `blik` alone opens where you were, and a folder at its last picture |
| `remember` | `50` | how many folders keep their last picture, 1 to 1000 |

### [files]
| key | default | what it does |
|---|---|---|
| `watch` | `true` | the list follows what other programs do in the folder |

### [clipboard]
| key | default | what it does |
|---|---|---|
| `image_command` | `["wl-copy", "--type", "{mime}"]` | the program ctrl+c gives the picture to; on X11 `["xclip", "-selection", "clipboard", "-t", "{mime}"]` |
| `text_command` | `["wl-copy"]` | the program ctrl+shift+c gives the path to; on X11 `["xclip", "-selection", "clipboard"]` |

On Windows both are empty and blik needs no program (chapter 20).

### [links]
| key | default | what it does |
|---|---|---|
| `folders` | `[]` | where a web page's link may lead (chapter 18), subfolders too: `["~/Pictures", "/srv/media"]`; empty = blik follows no link |
| `program` | `[]` | what shows the file, as in `["nautilus", "--select", "{path}"]`; `{folder}` is the folder it lies in; empty = your desktop's file manager |

### [plugins]
Each is a part of blik that can be switched off.

| key | default | what it does |
|---|---|---|
| `video` | `true` | videos in the list |
| `http` | `true` | pictures from the web |
| `ipc` | `true` | the control socket |
| `xmp` | `true` | ratings and labels from XMP files |
| `wasm` | `true` | the plugins below, all at once |
| `histogram` | `true` | the histogram under the full panel |
| `colours` | `true` | the main colours under it, and the order by colour |
| `lut` | `true` | shift+l |
| `peaking` | `true` | shift+f |
| `assess` | `true` | the line with sharpness and brightness, and the order by sharpness |
| `brisque` | `true` | the line with a quality score |
| `shake` | `true` | the line that warns of a slow shutter |
| `tilt` | `true` | the line that says a picture is not level |
| `phone` | `true` | the line that names a phone's processing |
| `screenshot` | `true` | the line that says a picture looks like a screenshot |
| `genre` | `true` | the `{genre}` word in a rename pattern |

### [perf]
| key | default | what it does |
|---|---|---|
| `thumb_workers` | `6` | pictures the grid reads at once, 1 to 64 |
| `cache_mb` | `256` | memory for pictures read ahead, in MiB, 32 to 4096 |
| `decode_max_mb` | `2048` | the most memory for one picture while it is decoded, and for all thumbnails together, in MiB, 256 to 65536; the first start writes a quarter of the memory |
| `gpu` | `true` | false draws on the processor and takes no graphics memory |
| `renderer` | `"glow"` | `"vulkan"`, `"vulkan-performance"`, `"gl"` or `"glow"`; only `"glow"` plays videos. On Windows also `"dx12"`, which blik takes by itself where the PC has no OpenGL 3 |
| `thumb_cache` | `false` | true keeps thumbnails on disk; worth it for a slow or network folder |

### [http]
| key | default | what it does |
|---|---|---|
| `max_mb` | `200` | the largest picture from the web, 1 to 4096 |

### [ipc]
| key | default | what it does |
|---|---|---|
| `server` | `"off"` | `"auto"` opens a control socket at every start (chapter 18) |

### [log]
| key | default | what it does |
|---|---|---|
| `events` | `false` | a log of numbers only: starts, times, stalls, memory; no names, no paths (the versions before 0.7 had it on) |

### [advanced]
| key | default | what it does |
|---|---|---|
| `open_folder_limit` | `20000` | Open folder refuses more pictures than this, at most 100000000; 0 is no limit |
| `jpeg_scaled_first_paint` | `true` | a large JPEG shows at the window's size first, whole when you zoom |

## 16. Every command and its keys

The name is what `[keys.*]` takes and `:` finds. A key without a word in front is the viewer's; the
others say where they hold.

<!-- commands -->

### navigate
| command | what it does | keys |
|---|---|---|
| `next` | next picture | `>` `j` `l` `right` |
| `prev` | previous picture | `<` `h` `k` `left` `backspace` |
| `first` | first picture | `g`; grid: `home` |
| `last` | last picture | `shift+g`; grid: `end` |
| `scroll_page_down` | a screen down in a strip, else next | `space` `pagedown` |
| `scroll_page_up` | a screen up in a strip, else previous | `pageup` |
| `scroll_top` | a strip's top, else first | `home` |
| `scroll_bottom` | a strip's bottom, else last | `end` |
| `pan_left` | pan left | `shift+left` |
| `pan_right` | pan right | `shift+right` |
| `pan_up` | pan up | `shift+up` |
| `pan_down` | pan down | `shift+down` |
| `grid_up` | grid: a row up | grid: `k` `up` |
| `grid_down` | grid: a row down | grid: `j` `down` |
| `grid_page_up` | grid: a page up | grid: `pageup` |
| `grid_page_down` | grid: a page down | grid: `pagedown` |
| `group_next` | next time group (in the time order) | `ctrl+right` |
| `group_prev` | previous time group | `ctrl+left` |

### view
| command | what it does | keys |
|---|---|---|
| `zoom_in` | zoom in | `plus` `equals` |
| `zoom_out` | zoom out | `minus` |
| `fit` | fit the window (reset the view) | `f` |
| `scale_fit` | scale: fit |  |
| `scale_fill` | scale: fill |  |
| `scale_actual` | scale: 100 % |  |
| `scale_width` | scale: the width |  |
| `scale_height` | scale: the height |  |
| `rotate_cw` | turn the view right | `r` |
| `rotate_ccw` | turn the view left | `shift+r` |
| `contrast_down` | less contrast on screen | `alt+1` |
| `contrast_up` | more contrast on screen | `alt+2` |
| `brightness_down` | darker on screen | `alt+3` |
| `brightness_up` | brighter on screen | `alt+4` |
| `tone_reset` | brightness and contrast as the file is | `alt+0` |
| `toggle_play` | play / pause | `p` |
| `frame_prev` | a frame back | `,` |
| `frame_next` | a frame forward | `.` |
| `toggle_info` | the information panel on / off | `i` |
| `video_stats` | mpv's stats page on / off | video: `shift+i`; tiles: `shift+i` |
| `lut_next` | next LUT preview | `shift+l` |
| `peaking_toggle` | focus peaking on / off | `shift+f` |
| `loupe` | loupe: the pixels under the pointer, 16 times | `shift+z` |
| `toggle_slideshow` | slideshow on / off | `s` |
| `slideshow_slower` | slideshow slower | `[` |
| `slideshow_faster` | slideshow faster | `]` |
| `slideshow_shuffle` | slideshow: in order / shuffled | `shift+s` |
| `toggle_grid` | grid on / off | `enter` `shift+enter` |
| `scale_cycle` | next scale mode | `0` |
| `scale_cycle_rev` | previous scale mode | `shift+0` |
| `grid_larger` | grid: larger cells | grid: `plus` `equals` |
| `grid_smaller` | grid: smaller cells | grid: `minus` |
| `grid_names` | grid: names under the pictures | grid: `shift+n` |
| `burst_fold` | grid: fold the bursts, or open them | grid: `alt+g` |
| `sort_next` | order: list, sharpest, colour, time | `shift+o` |
| `filter_bar` | the filter: stars, labels, kinds and typed words | `ctrl+f` |
| `filter_stars` | filter: one more star, 1 .. 5 or more, then all | `alt+f` |
| `spread_toggle` | two-page spreads on / off | `b` |
| `spread_shift` | shift the spreads' pairing | `shift+b` |
| `reading_order` | right to left / left to right | `alt+b` |
| `toggle_filter` | smoothing: auto, sharp, smooth | `n` |
| `toggle_fullscreen` | fullscreen on / off | `f11` |
| `fullscreen_off` | leave fullscreen | tiles: `esc` |
| `reload` | read the picture again | `f5` |
| `menu_bar` | menu bar on / off | `f10` |
| `view_picture` | view: the picture |  |
| `view_grid` | view: the folder as a grid |  |
| `view_rows` | view: the folder in filled rows |  |
| `view_details` | view: the folder as a list with details |  |
| `order_list` | order: the list's own |  |
| `order_name` | order: by name |  |
| `order_type` | order: by type |  |
| `order_pixels` | order: by pixels, the most first |  |
| `order_size` | order: by size, the largest first |  |
| `order_rating` | order: by rating, the best first |  |
| `order_reverse` | order: turned round |  |
| `order_sharpest` | order: sharpest first |  |
| `order_colour` | order: by colour |  |
| `order_time` | order: by time |  |
| `filter_all` | filter: off, every picture |  |
| `filter_pictures` | filter: only pictures |  |
| `filter_videos` | filter: only videos |  |
| `filter_any_kind` | filter: pictures and videos |  |
| `filter_rated` | filter: the rated |  |
| `filter_labelled` | filter: the labelled |  |
| `filter_no_screenshots` | filter: no screenshots |  |
| `theme_dark` | theme: dark |  |
| `theme_black` | theme: black |  |
| `theme_grey` | theme: grey |  |
| `theme_high_contrast` | theme: high contrast |  |
| `icon_both` | icon: the cat with both eyes open |  |
| `icon_wink` | icon: the cat that winks |  |
| `icon_one` | icon: the cat with one eye |  |
| `colour_management_toggle` | colour management (embedded profiles to sRGB) |  |
| `stats_report` | stats: a report on the marked or the list |  |
| `chrome_minimal` | chrome: minimal |  |
| `chrome_menus` | chrome: menus |  |
| `chrome_toolbar` | chrome: toolbar |  |
| `chrome_full` | chrome: full |  |

### compare
| command | what it does | keys |
|---|---|---|
| `compare` | compare on / off | `d`; compare: `esc` |
| `compare_swap` | swap the panes | compare: `x` |
| `compare_promote` | the shown one becomes the reference | compare: `shift+x` |
| `compare_blink` | hold: the other picture in the same place | compare: `b` |
| `compare_flip` | side by side / stacked | compare: `v` |
| `compare_link` | link the panes' zoom on / off | compare: `shift+d` |
| `compare_link_mode` | link: same region / same scale | compare: `z` |
| `compare_pin` | hold the shown one as a new pane | compare: `a` |
| `compare_unpin` | drop the active pane | compare: `shift+a` |
| `compare_next_pane` | the next pane active | compare: `ctrl+tab` |

### collage
| command | what it does | keys |
|---|---|---|
| `collage` | collage on / off | `w`; collage: `esc` |
| `collage_layout` | next layout | collage: `v` |
| `collage_more` | one picture more | collage: `plus` `equals` |
| `collage_fewer` | one picture fewer | collage: `minus` |
| `collage_left` | cursor left | collage: `h` `left` |
| `collage_right` | cursor right | collage: `l` `right` |
| `collage_up` | cursor up | collage: `k` `up` |
| `collage_down` | cursor down | collage: `j` `down` |
| `collage_page_next` | next page | collage: `space` |
| `collage_page_prev` | previous page | collage: `backspace` |
| `collage_slideshow_mode` | slideshow: pages / rolling | collage: `r` |
| `collage_open` | the picture full size, and back | collage: `enter` |
| `collage_layout_justified` | collage layout: justified |  |
| `collage_layout_grid` | collage layout: grid |  |
| `collage_layout_masonry` | collage layout: masonry |  |
| `collage_layout_featured` | collage layout: featured |  |

### tiles
| command | what it does | keys |
|---|---|---|
| `tiles` | video tiles on / off | `shift+w` |
| `tile_next` | focus the next tile | tiles: `tab` `ctrl+tab` |
| `tile_prev` | focus the previous tile | tiles: `shift+tab` `ctrl+shift+tab` |
| `tile_left` | focus the tile on the left | tiles: `alt+left` |
| `tile_right` | focus the tile on the right | tiles: `alt+right` |
| `tile_up` | focus the tile above | tiles: `alt+up` |
| `tile_down` | focus the tile below | tiles: `alt+down` |
| `tile_fill` | the tile fills the window, and back | tiles: `alt+enter` |
| `tile_close` | close the tile | tiles: `q` |
| `tiles_layout` | next layout | tiles: `alt+l` |
| `tile_big` | the tile takes the big place | tiles: `alt+b` |
| `tile_move_left` | move the tile left | tiles: `alt+shift+left` |
| `tile_move_right` | move the tile right | tiles: `alt+shift+right` |
| `tile_move_up` | move the tile up | tiles: `alt+shift+up` |
| `tile_move_down` | move the tile down | tiles: `alt+shift+down` |
| `tile_grow` | the tile larger | tiles: `alt+]` |
| `tile_shrink` | the tile smaller | tiles: `alt+[` |
| `tiles_pause_all` | pause / play every tile | tiles: `alt+p` |
| `tiles_sound` | sound on every tile / the focused one | tiles: `alt+a` |
| `tiles_fewer` | fewer tiles in the window, larger | tiles: `alt+pageup` |
| `tiles_more` | more tiles in the window, up to all | tiles: `alt+pagedown` |
| `tiles_reorder` | reorder the tiles by clicks | tiles: `alt+o` |
| `tiles_close_all` | close every tile | tiles: `alt+q` |
| `clip_screen_next` | next clip screen | tiles: `pagedown` |
| `clip_screen_prev` | previous clip screen | tiles: `pageup` |
| `clip_pick` | pick this screen | tiles: `y` |
| `clip_pick_same` | no visible difference | tiles: `equals` |
| `tile_sound_focused` | tile sound: the focused tile only |  |
| `tile_sound_all` | tile sound: every tile |  |
| `tiles_bar_bottom` | tiles bar: at the bottom |  |
| `tiles_bar_top` | tiles bar: at the top |  |
| `tiles_bar_left` | tiles bar: at the left |  |
| `tiles_bar_right` | tiles bar: at the right |  |
| `tiles_bar_off` | tiles bar: off |  |
| `tiles_layout_grid` | tiles layout: grid |  |
| `tiles_layout_centre` | tiles layout: centre |  |
| `tiles_layout_best` | tiles layout: best |  |
| `tiles_layout_mosaic` | tiles layout: mosaic |  |

### cull
| command | what it does | keys |
|---|---|---|
| `trash` | to the trash | `delete` |
| `delete_permanent` | delete for good (no undo) | `shift+delete` |
| `undo` | undo | `u` |
| `redo` | redo | `shift+u` |
| `mark_toggle` | mark on / off | `m`; video: `ctrl+m` |
| `mark_clear` | clear the marks | `shift+m` |
| `mark_range` | mark from the last marked to here | `alt+shift+m` |
| `mark_invert` | invert the marks | `ctrl+shift+m` |
| `burst_swap_marks` | swap the marks inside this burst | `ctrl+g` |
| `mark_below` | mark the less sharp ones | `alt+m` |
| `mark_dupes_keep_sharpest` | mark near duplicates but the sharpest | `alt+d` |
| `rename_marked` | rename | `f2` |
| `datefolders_marked` | move into date folders |  |
| `toggle_cull_arm` | arm / disarm the digit keys | `c` |
| `move_to_1` | move to target 1 | `1` |
| `copy_to_1` | copy to target 1 | `shift+1` |
| `move_to_2` | move to target 2 | `2` |
| `copy_to_2` | copy to target 2 | `shift+2` |
| `move_to_3` | move to target 3 | `3` |
| `copy_to_3` | copy to target 3 | `shift+3` |
| `move_to_4` | move to target 4 | `4` |
| `copy_to_4` | copy to target 4 | `shift+4` |
| `move_to_5` | move to target 5 | `5` |
| `copy_to_5` | copy to target 5 | `shift+5` |
| `move_to_6` | move to target 6 | `6` |
| `copy_to_6` | copy to target 6 | `shift+6` |
| `move_to_7` | move to target 7 | `7` |
| `copy_to_7` | copy to target 7 | `shift+7` |
| `move_to_8` | move to target 8 | `8` |
| `copy_to_8` | copy to target 8 | `shift+8` |
| `move_to_9` | move to target 9 | `9` |
| `copy_to_9` | copy to target 9 | `shift+9` |

### edit the file
| command | what it does | keys |
|---|---|---|
| `write_rotate_cw` | turn the file right | `alt+r` |
| `write_rotate_ccw` | turn the file left | `alt+shift+r` |
| `write_flip_horizontal` | flip the file left to right | `alt+h` |
| `write_flip_vertical` | flip the file upside down | `alt+v` |
| `crop` | crop the file | `alt+c` |

### export copies
| command | what it does | keys |
|---|---|---|
| `shrink` | smaller copies | `alt+s` |
| `shrink_prompt` | smaller copies, a typed size | `alt+shift+s` |
| `optimize_marked` | optimize: smaller copies, same pixels |  |
| `strip_marked` | strip: copies without metadata |  |
| `orient_marked` | orient: copies turned upright |  |
| `recompress_marked` | recompress: JPEG XL copies of JPEGs |  |
| `convert` | copies in another format | `alt+x` |
| `video_tools` | video tools: cut, frames | video: `alt+x` |
| `copy_image` | copy the picture | `ctrl+c` |
| `copy_path` | copy its path | `ctrl+shift+c` |
| `save_copy` | save a copy as... | `ctrl+s` |

### open with
| command | what it does | keys |
|---|---|---|
| `open_with` | open with... | `o` |
| `open_with_1` | open with entry 1 | `e` |
| `open_with_2` | open with entry 2 |  |
| `open_with_3` | open with entry 3 |  |
| `open_with_4` | open with entry 4 |  |
| `open_with_5` | open with entry 5 |  |
| `open_with_6` | open with entry 6 |  |
| `open_with_7` | open with entry 7 |  |
| `open_with_8` | open with entry 8 |  |
| `open_with_9` | open with entry 9 |  |

### folders
| command | what it does | keys |
|---|---|---|
| `toggle_tree` | folder tree on / off | `t` |
| `tree_hop` | focus: tree / content | `tab`; tree: `esc` |
| `tree_up` | tree: up | tree: `k` `up` |
| `tree_down` | tree: down | tree: `j` `down` |
| `tree_page_up` | tree: a page up | tree: `pageup` |
| `tree_page_down` | tree: a page down | tree: `pagedown` |
| `tree_home` | tree: top | tree: `g` `home` |
| `tree_end` | tree: bottom | tree: `end` `shift+g` |
| `tree_expand` | open the folder's branch | tree: `l` `right` |
| `tree_collapse` | close the folder's branch | tree: `h` `left` |
| `tree_toggle_expand` | open / close the branch | tree: `space` |
| `tree_open` | load the folder | tree: `enter` |
| `tree_open_recursive` | load the folder with its subfolders | tree: `shift+enter` |
| `tree_new_folder` | new folder | tree: `n` |
| `tree_toggle_hidden` | hidden folders on / off | tree: `.` |
| `tree_toggle_counts` | picture counts on / off | tree: `c` |
| `recent` | recent folders | `ctrl+r`; tree: `r` |
| `leave_book` | back out of the comic book | `alt+up` |
| `open_file` | open a file... | `ctrl+o` |
| `open_folder` | open a folder... | `ctrl+shift+o` |
| `set_target_1` | set target 1 to this folder | tree: `1` |
| `set_target_2` | set target 2 to this folder | tree: `2` |
| `set_target_3` | set target 3 to this folder | tree: `3` |
| `set_target_4` | set target 4 to this folder | tree: `4` |
| `set_target_5` | set target 5 to this folder | tree: `5` |
| `set_target_6` | set target 6 to this folder | tree: `6` |
| `set_target_7` | set target 7 to this folder | tree: `7` |
| `set_target_8` | set target 8 to this folder | tree: `8` |
| `set_target_9` | set target 9 to this folder | tree: `9` |

### app
| command | what it does | keys |
|---|---|---|
| `help` | this help | `?` `f1` `shift+/` |
| `palette` | command palette | `:` `ctrl+p` |
| `settings` | every setting, in a window | `ctrl+,` |
| `quit` | quit | `q` `esc` |

<!-- /commands -->

## 17. The command line

`blik [OPTIONS] FILE, FOLDER or URL ...`

| flag | what it does |
|---|---|
| `--grid` | start in the grid |
| `--recursive`, `-r` | folders with their subfolders |
| `--single` | only the named file |
| `--compare-pairs` | the files as pairs to compare |
| `--playlist=FILE` | the files and addresses a list names, one a line (chapter 18) |
| `--tiles` | the videos side by side; `--tiles=grid`, `centre`, `best` or `mosaic` |
| `--tile-sound` | `all` or `focused`, for this window |
| `--clip-screens`, `--clip-picks` | screens of labelled clips, and where the picks are written |
| `--clips-by-time` | the clips are matched by time, `=SECONDS` for where they begin |
| `--config` | another config file for this run |
| `--keys=mpv` | mpv's keys where they show on a picture |
| `--image-display-duration` | the slideshow's seconds, a day at most; `inf` to hold |
| `--http-header-fields` | headers (a login) for the server of the first web address you name; with only a list, for the server of its addresses if they are all of one, else for none |
| `--no-gpu` | draw on the processor |
| `--mpv-config`, `--mpv-profile` | the mpv folder and profile videos use |
| `--log-file` | libmpv's own log |
| `--verbose`, `-v` | say what blik does, on stdout |
| `--help`, `-h` | one screen; `--help all` has every flag, by group, and `man blik` these, the commands and the keys |
| `--version`, `-V` | the version, and what this build can do |
| `--input-ipc-server` | a control socket (chapter 18) |
| `--tile-into`, `--tile-view`, `--tile-starter`, `--tiles-bar-hidden` | for a program that fills a tiles window |
| `--selftest`, `--selftest-thumbs`, `--selftest-collage`, `--selftest-decode`, `--selftest-cull` | measurements without a window; the last one moves files and wants its own folder |

These work without a window, on files and whole folders. `blik NAME --help` has the flags of each.

| command | what it does |
|---|---|
| `blik shrink -o DIR` | smaller copies |
| `blik convert -o DIR --to FMT` | copies in another format; `--srgb` converts the colours |
| `blik optimize -o DIR` | the same pixels in fewer bytes |
| `blik strip -o DIR` | copies with nothing but the picture and its colour profile; `--gps-only` only without the place |
| `blik orient -o DIR` | copies turned upright |
| `blik recompress -o DIR` | JPEG to JPEG XL, `--restore` gives the same JPEG back |
| `blik rename` | names by capture date |
| `blik datefolders` | into folders by date |
| `blik fixext` | the right extension for what is in the file |
| `blik rawsplit` | the RAWs of pairs into `RAW/` |
| `blik undo` | takes the last of these four back |
| `blik check` | finds damaged files; `not checked` is one it could not look at, with the reason |
| `blik stats` | what is in a folder: formats, dates, cameras |
| `blik dupes` | lists the same and nearly the same pictures; deletes nothing |
| `blik pack --cbz` or `--pdf` | a folder as one comic archive or PDF; `-r` leaves out folders whose name begins with a dot |
| `blik sheet -o DIR` | contact sheets, also of a video |
| `blik theme NAME` | prints a theme's file |
| `blik init` | writes the config file |

A command's flags stand behind its name; only `--config FILE` may stand before it.
`rename`, `datefolders`, `fixext` and `rawsplit` only show what they would do until you add `--apply`.
Nothing writes over an existing file. `blik undo` puts a file back only if its old folder is still the
same one: when a link stands in its place now, the file stays and the folder is named.

## 18. Driving blik from a script

`blik --input-ipc-server=/path/to/socket` answers mpv's JSON protocol on that socket: `loadfile`,
`loadlist`, `playlist-next`, `set_property`, `get_property` and `observe_property` on `playlist-pos`,
`pause`, `path` and others, `keybind`, `show-text`, `quit`. `["blik", "NAME"]` runs any command of
chapter 16. With nothing named, blik starts empty and waits. The socket is yours alone and goes when
blik quits. `[ipc] server = "auto"` opens one at every start.

A tile has a socket of its own, and mpv's other commands work there too, `run` among them: whoever may write to it can
start programs as you. The command of a `keybind` there names no file to load, no address, and no letter as a number (`\x6c`).
Its `blik-tile-held` is `true` while the tile is out of sight, because the window shows fewer tiles or another one fills it;
it can be read and observed. The commands for the tiles themselves, such as `["blik", "tiles_fewer"]`, go to the window's
socket.

`loop-file` says whether the video on screen repeats, also when you chose that in the menu. On a picture it is what the
program set: `inf` keeps the slideshow on it.

A list for `loadlist` or `--playlist=FILE` has one path or address a line; a path without a `/` in front is
beside the list. A line that begins with `#` is a comment, but for this one, which says how the next picture is shown:

```
#BLIK-VIEW turn=90 mirror=1
/pictures/a.jpg
```

`turn` is 0, 90, 180 or 270, clockwise; `mirror` 0 or 1, done first. The file stays as it is until you turn or crop it
yourself; then it gets what you see. A plain tile does not turn pictures, one opened with `--tile-view` does.

A program that fills a tiles window can open a menu on one of its tiles, on that tile's socket:
`["blik", "menu_open", ID, TITLE, FILE]`, FILE with one `KEY<TAB>TEXT<TAB>NOTE` a line. You type to search, the arrows,
PageUp and PageDown move, Enter or a click picks, Esc closes it. What you picked comes back as mpv's `client-message`
event with the words NAME, `menu`, ID and KEY: NAME is the ID up to its first dash, KEY is empty when you picked nothing.

**A link in a web page** can show a file of this computer in your file manager:

```
blik://show?path=/pictures/2026/a%20b.jpg
```

The folder opens with the file marked. blik opens no file for it, shows no window of its own and tells the page nothing.
PATH is the whole path; every sign in it but letters without accents, digits and `- . _ ~ /` is written as `%XX`, its bytes in
UTF-8. The browser asks you first, as for every link to another program.

Any page can hold such a link, so blik does nothing until you name the folders it may lead into, and nothing outside of them is
ever looked at:

```
[links]
folders = ["~/Pictures", "/srv/media"]
```

The settings window has them too: `Ctrl+,`, Other programs. A link that blik refuses shows a short notice, at most one in ten
seconds; in a terminal `blik link` says more. If your file manager cannot mark a
file, the folder alone opens; `program` names another one. The package's menu entry `blik-link.desktop` is what the browser
starts. On Windows `blik link on` does it (chapter 20), on macOS nothing does yet.

## 19. Files blik writes

| where | what |
|---|---|
| `~/.config/blik/config.toml` | yours; written once, by `blik init` or the first start |
| `~/.config/blik/config.toml.new` | the new defaults after an upgrade |
| `~/.local/state/blik/session.toml` | the last folder, and each folder's last picture |
| `~/.local/state/blik/recent.toml` | the folders opened lately |
| `~/.local/state/blik/targets.toml` | targets set in the tree and saved |
| `~/.local/state/blik/edit-undo.toml` | the newest edit, so undo works after a restart |
| `~/.local/state/blik/events.log` | the log of `[log] events`, 1 MB at most and one older file |
| `~/.local/share/applications/blik.desktop` | the menu entry with another icon than the package's, when you picked one |
| `~/.cache/thumbnails/` | thumbnails, only with `[perf] thumb_cache = true` |

Deleted pictures go to the desktop's trash.

## 20. The Windows version
A version to try. Linux is the system blik is made for and tested on.

It does what this manual says, with these differences:
- a script cannot drive it (chapter 18);
- colours are shown as sRGB, and an HDR video in the range of a normal screen;
- the trash is the Recycle Bin; `u` takes a picture out of it again. A stick or a network drive has no bin, and somebody may
  have switched it off: Delete then says so and deletes nothing, while shift+Delete deletes for good as everywhere. To crop
  or turn pictures there, set `undo = "memory"` under `[edit]`;
- ctrl+c copies the picture itself, upright, not its file: that is what Paint, a letter or a chat takes;
- `o`, open with, has your programs from `[open_with]`, then the default app, then the list that Windows keeps;
- links in web pages (chapter 18) work after `blik link on` in a terminal, once more when you move blik's folder;
  `blik link off` ends it. A folder on another computer has to be named with its share: `'\\nas\photos'`, in single quotes;
- if another program renames the folder you are in, blik does not notice.

Some things need programs that Windows does not have. blik says so when one is missing; it is found once its folder is on
the PATH:
- `ffmpeg` with `ffprobe`: cut a video, make a GIF or WebP of a part, turn it, change it between mkv and mp4, take its
  sound out; the pixels of videos in the details list; `subs:` and `audio:` in the filter;
- `cjxl` from libjxl: `blik recompress`.

Keep the `lib` folder beside `blik.exe`: videos, comic books and JPEG XL need it. Without it the other pictures still
show. Videos also need OpenGL 3 or newer, which the maker's graphics driver brings; where it is missing, blik says so.
If pictures look wrong, try `renderer = "dx12"` under `[perf]`; videos do not play with it.

| where | what |
|---|---|
| `%APPDATA%\blik\config.toml` | yours, as in chapter 14 |
| `%APPDATA%\blik\mpv\` | yours: `mpv.conf` and `input.conf` for videos |
| `%LOCALAPPDATA%\blik\state\` | what chapter 19 lists under `~/.local/state/blik` |
| `%LOCALAPPDATA%\blik\thumbnails\` | thumbnails, only with `[perf] thumb_cache = true` |

The tree starts with the drives. Folders that Windows hides are hidden there too, until `.` shows them. In `config.toml`
write a folder with `/` or in single quotes, since `\` means something else between double ones: `1 = "D:/photos/keep"`.
blik.exe started from a terminal writes there, but the terminal does not wait for it.

## 21. The macOS version
A version to try, which you build yourself (README.md). Linux is the system blik is made for and tested on.

It does what this manual says, with these differences:
- Cmd works as ctrl does, and Cmd+Q, Cmd+H and the Dock are macOS' own;
- a photo's colours past sRGB show on every screen with Display P3, with no HDR and no setting; an HDR video alone in the window
  has its real brightness on a screen that goes past white (macOS 14 or newer), an HDR photo shows in the range of a normal one;
- the trash is macOS' own; `u` takes a picture out of it again;
- ctrl+c and ctrl+shift+c use macOS' own programs, not `wl-copy`, unless `[clipboard]` names others;
- `[perf] renderer` knows no `"gl"`, `"vulkan"` is Metal there, and `--no-gpu` has nothing to draw with;
- links in web pages (chapter 18) do nothing;
- `[ipc] server = "auto"` puts its socket into `$TMPDIR/blik-UID/`, UID being your user's number;
- files whose names begin with `._` are left out: macOS puts them beside pictures on memory cards;
- a comic book in a RAR5 archive that is encrypted or in several parts opens, and its pages say that they cannot be read.
- Homebrew's `ffmpeg` cannot write WebP, so the video tool "WebP" says that an encoder is missing; its `ffmpeg-full` can, once
  it is in your `PATH`, and so can the one of MacPorts.

The files are where chapter 19 lists them, but for the icon you picked: that is a file in `~/.local/state/blik`.
