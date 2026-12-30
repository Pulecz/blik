# What things are called

Every command, setting, choice, heading and button that blik shows has its name here, and whose word it is (D-526, DESIGN
sec 65). A name is taken from programs people know: two that agree win over one, and the menus of picture viewers come first,
then video players, then the desktops. The last column says who calls it so; where a program has other words for it, they
stand in quotes. "-": no program has it; the owner read all of those on 2026-12-30, and a new one waits for
the owner again.

Two tests read this file: a command, a setting, a choice or a button without a line here fails, and so does one that is called
something else in the program. What a thing was called before stays in `crates/blik-core/src/before.txt`, so that the command
palette and the search of the settings still find it.

Fixed: "picture" is what blik shows and "video" what it plays, "file" is either. The current one is under the cursor; the
selected ones are those picked with `m`. A menu says "Move to trash", never "delete", where it can be taken back. Names begin with a
capital, the rest is small. British spelling: "colour".

## Commands

### Navigation

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `next` | Next picture | Next | Next | Geeqie; Loupe |
| `prev` | Previous picture | Previous | Previous | Geeqie; Loupe |
| `first` | First picture | First | First | Ristretto; Viewnior |
| `last` | Last picture | Last | Last | Ristretto; Viewnior |
| `scroll_page_down` | Scroll down or next picture |  | a screen down in a strip, else next | IrfanView |
| `scroll_page_up` | Scroll up or previous picture |  | a screen up in a strip, else previous | IrfanView |
| `scroll_top` | Scroll to top or first picture |  | a strip's top, else first | IrfanView |
| `scroll_bottom` | Scroll to end or last picture |  | a strip's bottom, else last | IrfanView |
| `pan_left` | Scroll left |  | pan left | IrfanView |
| `pan_right` | Scroll right |  | pan right | IrfanView |
| `pan_up` | Scroll up |  | pan up | IrfanView |
| `pan_down` | Scroll down |  | pan down | IrfanView |
| `grid_up` | Grid: row up |  | grid: a row up | - |
| `grid_down` | Grid: row down |  | grid: a row down | - |
| `grid_page_up` | Grid: page up |  | grid: a page up | - |
| `grid_page_down` | Grid: page down |  | grid: a page down | - |
| `group_next` | Next time group |  | next time group (in the time order) | - |
| `group_prev` | Previous time group |  |  | - |

### View

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `zoom_in` | Zoom in |  |  | XnView; nomacs |
| `zoom_out` | Zoom out |  |  | XnView; nomacs |
| `fit` | Reset zoom |  | fit the window (reset the view); Fit | qView; Haruna |
| `scale_fit` | Fit to window |  | scale: fit; Fit the window | XnView; gThumb |
| `scale_fill` | Fill window |  | scale: fill; Fill the window | GIMP |
| `scale_actual` | Actual size (100 %) |  | scale: 100 % | gThumb "Actual size"; KDE "Zoom to Actual Size" |
| `scale_width` | Fit width |  | scale: the width; Fit the width | nomacs; qView |
| `scale_height` | Fit height |  | scale: the height; Fit the height | qView |
| `rotate_cw` | Rotate right |  | turn the view right; Rotate view right | Geeqie; Loupe |
| `rotate_ccw` | Rotate left |  | turn the view left; Rotate view left | Geeqie; Loupe |
| `contrast_down` | Decrease contrast |  | less contrast on screen; Less contrast | Haruna |
| `contrast_up` | Increase contrast |  | more contrast on screen; More contrast | Haruna |
| `brightness_down` | Decrease brightness |  | darker on screen; Darker | Haruna |
| `brightness_up` | Increase brightness |  | brighter on screen; Brighter | Haruna |
| `tone_reset` | Reset brightness and contrast | Reset | brightness and contrast as the file is; As the file is | Haruna "Reset Contrast" |
| `toggle_play` | Play / pause |  |  | nomacs; Haruna |
| `frame_prev` | Previous frame |  | a frame back; Frame back | nomacs; GridPlayer |
| `frame_next` | Next frame |  | a frame forward; Frame forward | nomacs; VLC |
| `toggle_info` | Show info |  | the information panel on / off; Information | XnView; nomacs |
| `video_stats` | Video statistics |  | mpv's stats page on / off; mpv's statistics | VLC |
| `lut_next` | Next LUT (preview) |  | next LUT preview | darktable "LUT 3D" |
| `peaking_toggle` | Focus peaking |  | focus peaking on / off; Focus peaking (preview) | darktable |
| `loupe` | Magnifying lens |  | loupe: the pixels under the pointer, 16 times; Loupe | MComix |
| `toggle_slideshow` | Start / stop slideshow | Start / stop | slideshow on / off; Start / stop | qView "Start Slideshow", "Stop Slideshow" |
| `slideshow_slower` | Slideshow slower | Slower | Slower | GridPlayer "Slower" |
| `slideshow_faster` | Slideshow faster | Faster | Faster | GridPlayer "Faster" |
| `slideshow_shuffle` | Slideshow in random order | Random order | slideshow: in order / shuffled; Shuffle on / off | XnView "Random order" |
| `toggle_grid` | Switch between picture and grid |  | grid on / off; Grid | IrfanView |
| `scale_cycle` | Next zoom mode |  | next scale mode; Next of these | Viewnior "Switch zoom modes"; MComix "Zoom modes" |
| `scale_cycle_rev` | Previous zoom mode |  | previous scale mode; The one before | Viewnior "Switch zoom modes"; MComix "Zoom modes" |
| `grid_larger` | Larger thumbnails |  | grid: larger cells; Larger cells | Geeqie "Large Thumbnails"; GIMP "Larger Previews" |
| `grid_smaller` | Smaller thumbnails |  | grid: smaller cells; Smaller cells | Geeqie "Small Thumbnails"; GIMP "Smaller Previews" |
| `grid_names` | Show file names |  | grid: names under the pictures; Names under the pictures | nomacs "Show Filename"; MComix "Show filename" |
| `burst_fold` | Group burst photos |  | grid: fold the bursts, or open them; Fold the bursts | darktable "group"; XnView "Burst Mode" |
| `sort_next` | Next sort order |  | order: list, sharpest, colour, time; Next order | - |
| `filter_bar` | Filter bar |  | the filter: stars, labels, kinds and typed words | XnView "Filter by"; nomacs "Filter" |
| `filter_stars` | Filter by rating | By rating | filter: one more star, 1 .. 5 or more, then all; One more star | darktable |
| `spread_toggle` | Double page mode |  | two-page spreads on / off | MComix |
| `spread_shift` | Shift double pages by one page |  | shift the spreads' pairing; Shift the pairing by a page | - |
| `reading_order` | Manga mode (right to left) |  | right to left / left to right | MComix "Manga mode" |
| `toggle_filter` | Scaling filter |  | smoothing: auto, sharp, smooth; Pixel filter | qimgv |
| `toggle_fullscreen` | Full screen |  | fullscreen on / off | nomacs; qView |
| `fullscreen_off` | Leave full screen |  | leave fullscreen | Ristretto; VLC |
| `reload` | Reload |  | read the picture again | gThumb; Loupe |
| `menu_bar` | Show menu bar |  | menu bar on / off; Menu bar for a moment | qView; KDE |
| `view_picture` | Picture view | Picture | view: the picture; Picture | gThumb |
| `view_grid` | Grid view | Grid | view: the folder as a grid; Grid | GIMP |
| `view_rows` | Rows view | Rows | view: the folder in filled rows; Rows | - |
| `view_details` | Details view | Details | view: the folder as a list with details; Details | KDE |
| `order_list` | Default sort order | Default | order: the list's own; As the folder is | qimgv "Default sorting mode:" |
| `order_name` | Sort by name | Name | order: by name; Name | Geeqie; XnView |
| `order_type` | Sort by type | Type | order: by type; Type | qView "Sort files by:", "Type"; MComix "Type" |
| `order_pixels` | Sort by dimensions | Dimensions | order: by pixels, the most first; Pixels | Geeqie "Dimensions" |
| `order_size` | Sort by file size | File size | order: by size, the largest first; Size | nomacs; Ristretto "file size" |
| `order_rating` | Sort by rating | Rating | order: by rating, the best first; Rating | Geeqie |
| `order_reverse` | Reverse order |  | order: turned round; Turned round | gThumb |
| `order_sharpest` | Sort by sharpness | Sharpness | order: sharpest first; Sharpest first | - |
| `order_colour` | Sort by colour | Colour | order: by colour; Colour | - |
| `order_time` | Sort by date taken | Date taken | order: by time; Date taken | Viewnior "Date Taken" |
| `filter_all` | Filter: show all | Show all | filter: off, every picture; Everything | Geeqie "Show all" |
| `filter_pictures` | Filter: pictures only | Pictures only | filter: only pictures; Only pictures | - |
| `filter_videos` | Filter: videos only | Videos only | filter: only videos; Only videos | - |
| `filter_any_kind` | Filter: pictures and videos | Pictures and videos | Pictures and videos | - |
| `filter_rated` | Filter: rated | Rated | filter: the rated; Only the rated | - |
| `filter_labelled` | Filter: with colour label | With colour label | filter: the labelled; Only the labelled | Geeqie |
| `filter_no_screenshots` | Filter: hide screenshots | Hide screenshots | filter: no screenshots; No screenshots | - |
| `theme_dark` | Theme: dark | Dark | Dark | qimgv "Dark"; gThumb "Dark" |
| `theme_black` | Theme: black | Black | Black | qimgv "Black"; gThumb "Black" |
| `theme_grey` | Theme: grey | Grey | Grey | darktable "grey" |
| `theme_high_contrast` | Theme: high contrast | High contrast | High contrast | - |
| `icon_both` | Icon: both eyes open | Both eyes open | icon: the cat with both eyes open; Both eyes | - |
| `icon_wink` | Icon: winking | Winking | icon: the cat that winks; A wink | - |
| `icon_one` | Icon: one eye | One eye | icon: the cat with one eye; One eye | - |
| `colour_management_toggle` | Colour management |  | colour management (embedded profiles to sRGB) | XnView; nomacs |
| `stats_report` | Statistics |  | stats: a report on the marked or the list; Report on the folder | VLC |
| `chrome_minimal` | Toolbars: none | None | chrome: minimal; None (minimal) | Geeqie "None" |
| `chrome_menus` | Toolbars: menu bar | Menu bar | chrome: menus; Menus | Geeqie "Menu bar" |
| `chrome_toolbar` | Toolbars: toolbar | Toolbar | chrome: toolbar; Toolbar | MComix |
| `chrome_full` | Toolbars: menu bar and toolbar | Menu bar and toolbar | chrome: full; Both (full) | - |

### Edit

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `write_rotate_cw` | Rotate right (lossless) |  | turn the file right; Rotate the file right | XnView "right (lossless)" |
| `write_rotate_ccw` | Rotate left (lossless) |  | turn the file left; Rotate the file left | XnView "left (lossless)" |
| `write_flip_horizontal` | Flip horizontally (lossless) |  | flip the file left to right; Flip the file left-right | XnView; VLC "Flip horizontally" |
| `write_flip_vertical` | Flip vertically (lossless) |  | flip the file upside down | XnView; VLC "Flip vertically" |
| `crop` | Crop... |  | crop the file; Crop the file... | XnView; Viewnior |

### Export

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `shrink` | Export resized copies | Resized copies | smaller copies; Smaller | - |
| `shrink_prompt` | Export resized copies, choose size... | Resized copies, choose size... | smaller copies, a typed size; Smaller, size... | - |
| `optimize_marked` | Export optimized copies (lossless) | Optimized copies (lossless) | optimize: smaller copies, same pixels; Fewer bytes, same pixels | - |
| `strip_marked` | Export copies without metadata | Copies without metadata | strip: copies without metadata; Without metadata | - |
| `orient_marked` | Export copies with EXIF rotation applied | Copies with EXIF rotation applied | orient: copies turned upright; Turned upright | - |
| `recompress_marked` | Export JPEG XL copies of JPEGs (lossless) | JPEG XL copies of JPEGs (lossless) | recompress: JPEG XL copies of JPEGs; As JPEG XL | - |
| `convert` | Convert to... |  | copies in another format; In another format... | XnView |
| `video_tools` | Video tools... |  | video tools: cut, frames | - |
| `copy_image` | Copy picture |  | copy the picture | Geeqie |
| `copy_path` | Copy path |  | copy its path; Copy the path | XnView; Geeqie |
| `save_copy` | Save a copy... |  | save a copy as... | XnView; GIMP |

### Compare

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `compare` | Compare |  | compare on / off | XnView |
| `compare_swap` | Swap pictures |  | swap the panes; Swap the pictures | nomacs "Swap"; GIMP "Swap" |
| `compare_promote` | Use as reference |  | the shown one becomes the reference; This one is the reference | XnView |
| `compare_blink` | Show the other picture while held |  | hold: the other picture in the same place; Hold the button: the other picture in the same place | - |
| `compare_flip` | Side by side / stacked |  |  | Geeqie "Side by Side"; darktable "side-by-side" |
| `compare_link` | Synchronize zoom |  | link the panes' zoom on / off; Zoom together on / off | nomacs "Synchronize View"; GridPlayer "Seek Sync" |
| `compare_link_mode` | Synchronize by: same area / same scale |  | link: same region / same scale; Together: same part / same pixel size | - |
| `compare_pin` | Pin picture in its own pane |  | hold the shown one as a new pane; Keep as another pane | - |
| `compare_unpin` | Close pane |  | drop the active pane; Drop this pane | XnView "Close View" |
| `compare_next_pane` | Next pane |  | the next pane active | Geeqie |

### Collage

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `collage` | Collage |  | collage on / off | - |
| `collage_layout` | Next collage layout | Next layout | next layout | darktable "previous layout" |
| `collage_more` | More pictures in the collage | More pictures | one picture more | - |
| `collage_fewer` | Fewer pictures in the collage | Fewer pictures | one picture fewer | - |
| `collage_left` | Collage: cursor left |  | cursor left | GIMP "Cursor Left" |
| `collage_right` | Collage: cursor right |  | cursor right | GIMP "Cursor Right" |
| `collage_up` | Collage: cursor up |  | cursor up | GIMP "Cursor Up" |
| `collage_down` | Collage: cursor down |  | cursor down | GIMP "Cursor Down" |
| `collage_page_next` | Next collage page | Next page | next page | XnView "Next page"; Geeqie "Next page" |
| `collage_page_prev` | Previous collage page | Previous page | previous page | XnView "Previous page"; Geeqie "Previous page" |
| `collage_slideshow_mode` | Collage slideshow: by page / by picture | Slideshow by page / by picture | slideshow: pages / rolling; Slideshow by pages / by pictures | - |
| `collage_open` | Open the picture full size, and back | Open full size, and back | the picture full size, and back; This one full size, and back | - |
| `collage_layout_justified` | Collage layout: rows | Layout: rows | collage layout: justified; Rows | - |
| `collage_layout_grid` | Collage layout: grid | Layout: grid | Grid | - |
| `collage_layout_masonry` | Collage layout: columns | Layout: columns | collage layout: masonry; Columns | - |
| `collage_layout_featured` | Collage layout: one large | Layout: one large | collage layout: featured; One large | - |

### Video tiles

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `tiles` | Video tiles |  | video tiles on / off | - |
| `tile_next` | Next tile |  | focus the next tile | GridPlayer "Next Video" |
| `tile_prev` | Previous tile |  | focus the previous tile | GridPlayer "Previous Video" |
| `tile_left` | Go to the tile on the left |  | focus the tile on the left | - |
| `tile_right` | Go to the tile on the right |  | focus the tile on the right | - |
| `tile_up` | Go to the tile above |  | focus the tile above | - |
| `tile_down` | Go to the tile below |  | focus the tile below | - |
| `tile_fill` | Maximize / restore tile |  | the tile fills the window, and back; This tile fills the window | GTK "Maximize", "Restore" |
| `tile_close` | Close tile |  | close the tile; Close this tile | GridPlayer "Close" |
| `tiles_layout` | Next tile layout | Next layout | next layout | darktable "previous layout" |
| `tile_big` | Make this the large tile |  | the tile takes the big place; This tile in the big place | - |
| `tile_move_left` | Move tile left |  | move the tile left | - |
| `tile_move_right` | Move tile right |  | move the tile right | - |
| `tile_move_up` | Move tile up |  | move the tile up | XnView "Move up" |
| `tile_move_down` | Move tile down |  | move the tile down | XnView "Move down" |
| `tile_grow` | Enlarge tile |  | the tile larger; This tile larger | Viewnior "Enlarge the image" |
| `tile_shrink` | Shrink tile |  | the tile smaller; This tile smaller | Viewnior "Shrink the image" |
| `tiles_pause_all` | Play / pause all |  | pause / play every tile; Pause / play all | GridPlayer "Play / Pause" |
| `tiles_sound` | Tile sound: active / all | Sound: active / all | sound on every tile / the focused one; Sound: all / one | - |
| `tiles_fewer` | Fewer tiles |  | fewer tiles in the window, larger; Fewer tiles, larger | - |
| `tiles_more` | More tiles |  | more tiles in the window, up to all | - |
| `tiles_reorder` | Rearrange tiles |  | reorder the tiles by clicks; Reorder by clicks | - |
| `tiles_close_all` | Close all tiles |  | close every tile | qView "Close All"; GIMP "Close All" |
| `clip_screen_next` | Next clip screen | Next screen | Next screen | - |
| `clip_screen_prev` | Previous clip screen | Previous screen | Previous screen | - |
| `clip_pick` | Pick this clip |  | pick this screen; Pick this one | - |
| `clip_pick_same` | No visible difference |  |  | - |
| `tile_sound_focused` | Tile sound: active tile only | Sound: active tile only | tile sound: the focused tile only; Sound of one | - |
| `tile_sound_all` | Tile sound: all tiles | Sound: all tiles | tile sound: every tile; Sound of all | - |
| `tiles_bar_bottom` | Tile toolbar: bottom | Bottom | tiles bar: at the bottom; At the bottom | Ristretto "Bottom" |
| `tiles_bar_top` | Tile toolbar: top | Top | tiles bar: at the top; At the top | Ristretto "Top" |
| `tiles_bar_left` | Tile toolbar: left | Left | tiles bar: at the left; At the left | Ristretto "Left" |
| `tiles_bar_right` | Tile toolbar: right | Right | tiles bar: at the right; At the right | Ristretto "Right" |
| `tiles_bar_off` | Tile toolbar: off | Off | tiles bar: off; Off | qimgv "Off" |
| `tiles_layout_grid` | Tile layout: grid | Layout: grid | tiles layout: grid; Grid | GridPlayer "Grid" |
| `tiles_layout_centre` | Tile layout: large in the centre | Layout: large in the centre | tiles layout: centre; Centre | - |
| `tiles_layout_best` | Tile layout: best fit | Layout: best fit | tiles layout: best; Best | XnView "Best fit"; Viewnior "Best Fit" |
| `tiles_layout_mosaic` | Tile layout: mosaic | Layout: mosaic | tiles layout: mosaic; Mosaic | VLC "Mosaic" |

### Select, move and delete

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `trash` | Move to trash |  | to the trash; Move to the trash | qView; qimgv |
| `delete_permanent` | Delete permanently |  | delete for good (no undo) | qView; qimgv |
| `undo` | Undo |  |  | all |
| `redo` | Redo |  |  | all |
| `mark_toggle` | Select / unselect |  | mark on / off; Mark / unmark | IrfanView |
| `mark_clear` | Select none |  | clear the marks | XnView; Geeqie |
| `mark_range` | Select range from the last selected |  | mark from the last marked to here | darktable |
| `mark_invert` | Invert selection |  | invert the marks | Haruna |
| `burst_swap_marks` | Invert selection in this burst |  | swap the marks inside this burst; Swap the marks in this burst | - |
| `mark_below` | Select the less sharp pictures |  | mark the less sharp ones | - |
| `mark_dupes_keep_sharpest` | Select duplicates, keep the sharpest |  | mark near duplicates but the sharpest; Mark the near duplicates, keep the sharpest | Geeqie "Find duplicates"; gThumb "Find Duplicates" |
| `rename_marked` | Rename... |  | rename | XnView; qView |
| `datefolders_marked` | Move into date folders... |  | move into date folders | - |
| `toggle_cull_arm` | Keys 1 to 9 on / off |  | arm / disarm the digit keys | - |
| `move_to_1` | Move to folder 1 |  | move to target 1 | XnView |
| `copy_to_1` | Copy to folder 1 |  | copy to target 1 | XnView |
| `move_to_2` | Move to folder 2 |  | move to target 2 | XnView |
| `copy_to_2` | Copy to folder 2 |  | copy to target 2 | XnView |
| `move_to_3` | Move to folder 3 |  | move to target 3 | XnView |
| `copy_to_3` | Copy to folder 3 |  | copy to target 3 | XnView |
| `move_to_4` | Move to folder 4 |  | move to target 4 | XnView |
| `copy_to_4` | Copy to folder 4 |  | copy to target 4 | XnView |
| `move_to_5` | Move to folder 5 |  | move to target 5 | XnView |
| `copy_to_5` | Copy to folder 5 |  | copy to target 5 | XnView |
| `move_to_6` | Move to folder 6 |  | move to target 6 | XnView |
| `copy_to_6` | Copy to folder 6 |  | copy to target 6 | XnView |
| `move_to_7` | Move to folder 7 |  | move to target 7 | XnView |
| `copy_to_7` | Copy to folder 7 |  | copy to target 7 | XnView |
| `move_to_8` | Move to folder 8 |  | move to target 8 | XnView |
| `copy_to_8` | Copy to folder 8 |  | copy to target 8 | XnView |
| `move_to_9` | Move to folder 9 |  | move to target 9 | XnView |
| `copy_to_9` | Copy to folder 9 |  | copy to target 9 | XnView |

### Folders

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `toggle_tree` | Folder tree |  | folder tree on / off | Geeqie "View as Tree", "Folders" |
| `tree_hop` | Switch between tree and pictures |  | focus: tree / content | IrfanView |
| `tree_up` | Folder tree: up |  | tree: up | - |
| `tree_down` | Folder tree: down |  | tree: down | - |
| `tree_page_up` | Folder tree: page up |  | tree: a page up | - |
| `tree_page_down` | Folder tree: page down |  | tree: a page down | - |
| `tree_home` | Folder tree: top |  | tree: top | - |
| `tree_end` | Folder tree: bottom |  | tree: bottom | - |
| `tree_expand` | Expand folder |  | open the folder's branch | VLC "Expand"; XnView "Expand All" |
| `tree_collapse` | Collapse folder |  | close the folder's branch | VLC "Collapse"; XnView "Collapse All" |
| `tree_toggle_expand` | Expand / collapse folder |  | open / close the branch | Geeqie "Expand or collapse pane" |
| `tree_open` | Open selected folder |  | load the folder | VLC "Open Folder" |
| `tree_open_recursive` | Open selected folder with subfolders |  | load the folder with its subfolders | XnView "Include subfolders"; MComix "With subdirectories" |
| `tree_new_folder` | New folder... |  | new folder | XnView, Geeqie, gThumb |
| `tree_toggle_hidden` | Show hidden folders |  | hidden folders on / off; Hidden folders | KDE "Show Hidden Files"; PCManFM "Show Hidden" |
| `tree_toggle_counts` | Show file counts |  | picture counts on / off; Numbers of pictures | - |
| `recent` | Recent folders... |  | recent folders | Geeqie "Open recent..."; nomacs "Recent Files" |
| `leave_book` | Close comic book |  | back out of the comic book; Leave the comic book | - |
| `open_file` | Open file... |  | open a file...; Open... | VLC; Geeqie |
| `open_folder` | Open folder... |  | open a folder... | VLC; Viewnior |
| `set_target_1` | Use this folder as folder 1 |  | set target 1 to this folder | - |
| `set_target_2` | Use this folder as folder 2 |  | set target 2 to this folder | - |
| `set_target_3` | Use this folder as folder 3 |  | set target 3 to this folder | - |
| `set_target_4` | Use this folder as folder 4 |  | set target 4 to this folder | - |
| `set_target_5` | Use this folder as folder 5 |  | set target 5 to this folder | - |
| `set_target_6` | Use this folder as folder 6 |  | set target 6 to this folder | - |
| `set_target_7` | Use this folder as folder 7 |  | set target 7 to this folder | - |
| `set_target_8` | Use this folder as folder 8 |  | set target 8 to this folder | - |
| `set_target_9` | Use this folder as folder 9 |  | set target 9 to this folder | - |

### Open with

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `open_with` | Open with... |  |  | qimgv; Geeqie |
| `open_with_1` | Open with program 1 |  | open with entry 1 | - |
| `open_with_2` | Open with program 2 |  | open with entry 2 | - |
| `open_with_3` | Open with program 3 |  | open with entry 3 | - |
| `open_with_4` | Open with program 4 |  | open with entry 4 | - |
| `open_with_5` | Open with program 5 |  | open with entry 5 | - |
| `open_with_6` | Open with program 6 |  | open with entry 6 | - |
| `open_with_7` | Open with program 7 |  | open with entry 7 | - |
| `open_with_8` | Open with program 8 |  | open with entry 8 | - |
| `open_with_9` | Open with program 9 |  | open with entry 9 | - |

### General

| Command | Name | In its submenu | Before | Called so by |
|---|---|---|---|---|
| `help` | Keyboard shortcuts |  | this help; Keys | nomacs; Loupe |
| `palette` | Command palette... |  | command palette | - |
| `settings` | Settings... |  | every setting, in a window | XnView; qView |
| `quit` | Quit |  |  | all |

## Settings

### Appearance

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `look` | Appearance | Look | nomacs; GIMP |
| group | Theme | Colours | qimgv; GIMP |
| `ui.theme` | Theme |  | qimgv; GIMP |
| `ui.theme = dark` | Dark |  | XnView, Geeqie, gThumb |
| `ui.theme = black` | Black, for OLED screens |  | - |
| `ui.theme = grey` | Grey, for judging colour |  | - |
| `ui.theme = high-contrast` | High contrast |  | - |
| `colors` | Custom colours | Single colours | KDE |
| `view.transparency` | Transparency | Behind see-through pictures | MComix; VLC |
| `view.transparency = checker` | Checkerboard |  | VLC, GIMP |
| `view.transparency = background` | Background colour | Plain | XnView "Background color"; nomacs "Background Color" |
| group | Window | Around the picture | qView |
| `ui.chrome` | Toolbars | Bars | nomacs; MComix |
| `ui.chrome = minimal` | None |  | XnView, Geeqie, gThumb |
| `ui.chrome = menus` | Menu bar | a menu bar | Geeqie, Viewnior, GTK |
| `ui.chrome = toolbar` | Toolbar | a toolbar | XnView, nomacs, gThumb |
| `ui.chrome = full` | Menu bar and toolbar | both | - |
| `icon` | Application icon | blik's icon | - |
| group | Controls over the picture | Bar over a picture | VLC "Controls"; Celluloid "Show/hide the controls" |
| `view.picture_strip` | Show controls on hover | Show it when the pointer is near | - |
| `view.strip_height` | Height of the controls | Its height | - |
| `view.strip_neighbour_preview` | Show preview thumbnail | Small picture over < and > | Haruna |

### Pictures

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `pictures` | Pictures |  | XnView, nomacs, gThumb |
| group | Sorting | Order | Haruna |
| `view.sort` | Sort by |  | XnView; Ristretto |
| `view.sort = natural` | Natural order, 2 before 10 | name, 2 before 10 | XnView "Natural" |
| `view.sort = name` | Name | name, letter by letter | XnView, nomacs, Geeqie |
| `view.sort = mtime` | Date modified | time of the file | qView |
| `view.sort = size` | File size | size | XnView, nomacs, Geeqie |
| `view.sort_reverse` | Reverse order | Backwards | gThumb |
| `view.recursive` | Include subfolders | With all folders below | XnView; Geeqie |
| `view.list_end` | After the last picture |  | qimgv "After reaching the end:", "Go to the next folder", "Loop folder" |
| `view.list_end = folder` | Go to the next folder | the next folder | qimgv |
| `view.list_end = first` | Loop folder | the first one again | qimgv |
| `view.list_end = stop` | Stop | nowhere | XnView, Geeqie, gThumb |
| group | Zoom | Size in the window | Geeqie; gThumb |
| `view.fullscreen_fit` | Zoom in full screen | In full screen | VLC "Fit to Screen"; qView "Fit width" |
| `view.fullscreen_fit = fit` | Fit to window | all of it in sight | - |
| `view.fullscreen_fit = actual` | Actual size | its real size | gThumb |
| `view.fullscreen_fit = width` | Fit width | as wide as the screen | nomacs, qView, qimgv |
| `view.fullscreen_fit = height` | Fit height | as high as the screen | qView, YACReader |
| `view.fullscreen_fit = fill` | Fill window | no edge left free | GIMP "Fill Window"; XnView "fill" |
| `view.strip_detect` | Long strips: fit width, start at the top | Long strips open at their top | - |
| `view.remember` | Keep zoom of each picture | Zoom of a picture you return to | nomacs "Always keep zoom"; gThumb "Keep previous zoom" |
| `view.remember = session` | Until blik closes | As you left it | - |
| `view.remember = off` | Off | Fitted | XnView, Geeqie, qimgv |
| `view.loupe` | Magnifying lens | The loupe is | MComix |
| `view.loupe = both` | Both |  | Geeqie, darktable, GTK |
| `view.loupe = panel` | Panel | A panel | XnView |
| `view.loupe = lens` | Lens | A lens | Geeqie, darktable |
| group | Colour management | Colour | XnView; nomacs |
| `view.colour_management` | Use colour profiles | Follow a picture's colour profile | Geeqie |
| `view.wide_colour` | Wide colour gamut | Colours past sRGB | - |
| `view.wide_colour = auto` | Automatic |  | XnView, Geeqie, VLC |
| `view.wide_colour = on` | On | Always | XnView, Geeqie, qimgv |
| `view.wide_colour = off` | Off | Never | XnView, Geeqie, qimgv |
| `view.hdr` | HDR | Real brightness of HDR | VLC; darktable |
| `view.hdr = auto` | Automatic |  | XnView, Geeqie, VLC |
| `view.hdr = off` | Off | Never | XnView, Geeqie, qimgv |

### Slideshow

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `slideshow` | Slideshow |  | XnView; nomacs |
| group | Playback | Time and order | VLC; GridPlayer |
| `view.slideshow_secs` | Delay between pictures | Seconds for a picture | gThumb "Delay before changing image:"; MComix "Slideshow delay (in seconds):" |
| `view.slideshow_step` | Delay step | [ and ] change it by | - |
| `view.slideshow_order` | Order |  | XnView |
| `view.slideshow_order = in-order` | As sorted | As listed | - |
| `view.slideshow_order = shuffle` | Random | Shuffled | nomacs, Geeqie, qView |
| `view.slideshow_loop` | Loop slideshow | Begin again after the last one | qimgv; IrfanView |
| `view.slideshow_hover_pause` | Pause on hover | Wait while the pointer is over it | - |
| group | Transition | From one to the next | Geeqie; XnView |
| `view.slideshow_transition` | Transition effect | Change | XnView "Transition effects"; nomacs "Fade" |
| `view.slideshow_transition = none` | None | At once | XnView, Geeqie, gThumb |
| `view.slideshow_transition = fade` | Fade |  | XnView, nomacs, darktable |
| `view.slideshow_fade_ms` | Transition duration | A fade takes | Geeqie |
| `view.slideshow_scroll` | Scroll long pictures | Long pictures are read | qimgv "Enable smooth scrolling" |
| `view.slideshow_scroll = steps` | In steps |  | - |
| `view.slideshow_scroll = smooth` | Smoothly | Evenly | - |
| `view.slideshow_scroll_secs` | Time per screen | One screen of them takes | - |
| group | Progress bar | Line at the bottom edge | GTK |
| `view.slideshow_progress` | Show progress bar | Show it | GTK "progress bar" |
| `view.slideshow_progress = windowed` | In a window | in the window | - |
| `view.slideshow_progress = fullscreen` | In full screen |  | - |
| `view.slideshow_progress = always` | Always |  | VLC, darktable, MComix |
| `view.slideshow_progress = never` | Never |  | XnView, qView, VLC |
| `view.slideshow_progress_px` | Progress bar height | How thick | GTK "progress bar" |
| `view.slideshow_progress_color` | Progress bar colour | Its colour | GTK "progress bar" |
| `view.slideshow_progress_color` empty | white |  | gThumb, VLC, darktable |
| group | Collage |  | - |
| `collage.count` | Pictures per page | Pictures on a page | - |
| `collage.layouts` | Layouts | Layouts, in this order | darktable |
| `collage.layouts` empty | All four |  | - |
| `collage.slideshow` | Slideshow changes | The slideshow there changes | - |
| `collage.slideshow = pages` | Whole page | The page | - |
| `collage.slideshow = rolling` | One picture |  | - |

### Information

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `info` | Information |  | gThumb; VLC |
| group | Info panel | Panel on i | XnView |
| `info.shows` | Info panel shows | i shows | XnView "Info panels" |
| `info.shows = full` | All details | Everything | - |
| `info.shows = short` | Short | The short one | - |
| `info.shows = both` | Short, then all |  | - |
| `info.fields` | Fields of the short panel | In the short one | XnView "All fields" |
| `info.fields` empty | None | nothing | XnView, Geeqie, gThumb |
| `info.full_fields` | Fields of the full panel | In the full one | XnView "All fields" |
| `info.full_fields` empty | None | nothing | XnView, Geeqie, gThumb |
| `info.video_fields` | Fields for videos | On a video | XnView "All fields" |
| `info.video_fields` empty | None | nothing | XnView, Geeqie, gThumb |
| group | More about the picture | What it adds to a picture | - |
| `plugins.histogram` | Histogram |  | Geeqie; nomacs |
| `plugins.colours` | Dominant colours | Five main colours | - |
| `plugins.xmp` | Rating and colour label | Stars and label | Geeqie "Color labels" |
| `plugins.assess` | Sharpness, brightness and noise |  | VLC "Sharpness", "Brightness", "Noise" |
| `plugins.brisque` | Picture quality score | Quality as one number | VLC "Image quality"; MComix "Image quality" |
| `plugins.shake` | Camera shake warning | Risk of a shaken photo | - |
| `plugins.tilt` | Tilted horizon | Tilted photos | - |
| `plugins.phone` | Phone processing | What a phone did to its photo | - |
| `plugins.screenshot` | Detect screenshots | Screenshots are named | - |
| group | Messages | At the bottom of the window | VLC; GIMP |
| `view.key_answers` | On-screen messages | Each key says what it did | Haruna "OSD Message"; VLC "Enable OSD" |

### Grid

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `grid` | Grid |  | darktable; GIMP |
| group | Thumbnails | Cells | nomacs; gThumb |
| `grid.shape` | View at start | View at the start | Viewnior "Last Used Mode" |
| `grid.shape = -` | Last used | the one used last | XnView |
| `grid.shape = folder` | Grid | one shape for all | XnView, nomacs, Geeqie |
| `grid.shape = rows` | Rows | rows, no gaps | gThumb, VLC |
| `grid.shape = details` | Details | a list with sizes and dates | darktable, KDE |
| `grid.cell` | Thumbnail size | Size of a cell | XnView; Ristretto |
| `grid.names` | Show file names | Names under the pictures | nomacs "Show Filename"; MComix "Show filename" |
| `grid.name_format` | Name template | What stands there | XnView |
| `grid.name_format` empty | File name | the name | XnView, nomacs, Geeqie |
| `grid.stars` | Show rating | Stars in the corner | nomacs "Rating"; Geeqie "Rating" |
| `grid.line` | Status bar | Line under the grid | XnView; VLC |
| group | Burst photos | Photos taken in a row | XnView "Burst Mode" |
| `grid.bursts` | Group burst photos | Three or more of them | darktable "group", "collapse grouped images"; XnView "Burst Mode" |
| `grid.bursts = line` | Joined |  | - |
| `grid.bursts = folded` | Collapsed | One cell | XnView |
| `grid.bursts = off` | Off | As any | XnView, Geeqie, qimgv |
| `grid.burst_gap_s` | Longest gap in a burst | At most so far apart | - |
| `cull.group_gap_s` | Gap between time groups | A new group after a pause of | - |
| group | Video thumbnails | Videos in the grid | XnView |
| `grid.video_slideshow` | Animated video thumbnails | Flip through their pictures | - |
| `grid.video_slideshow = selected` | Current video | under the cursor | - |
| `grid.video_slideshow = hover` | On hover | under the pointer | - |
| `grid.video_slideshow = both` | Current and on hover | under both | - |
| `grid.video_slideshow = off` | Off | never | XnView, Geeqie, qimgv |

### Folders

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `folders` | Folders |  | Geeqie; gThumb |
| group | Folder tree |  | Geeqie "View as Tree", "Folders" |
| `tree.open_on_start` | Show folder tree at start | Show it at the start | - |
| `tree.start` | Root of the tree | It begins with | nomacs "Choose Root Directory"; KDE "Root Folder" |
| `tree.start = places` | Places | your places | Geeqie, darktable, KDE |
| `tree.start = root` | Root folder | the whole disk | KDE |
| `tree.start = folder` | Current folder | the open folder | XnView, Geeqie |
| `tree.width` | Tree width | Its width | - |
| `tree.show_hidden` | Show hidden folders |  | KDE "Show Hidden Files"; GTK "Show Hidden Files" |
| `tree.counts` | Show file counts | Count the files of each folder | - |
| `tree.count_below` | Count subfolders of closed folders | Count below closed folders too | - |
| group | Startup and opening | Opening | Ristretto "Startup"; KDE "Startup" |
| `session.resume` | Restore last session | Go on where you were | Geeqie "Restore last path" |
| `session.remember` | Number of remembered folders | Folders it remembers | Geeqie "Recent folder list maximum size" |
| `tree.recent` | Number of recent folders | Folders in the list of recent ones | Haruna "Maximum recent files" |
| `view.open_folder_recursive` | Open folders with their subfolders | Open folder takes those below too | XnView "Include subfolders" |
| `advanced.open_folder_limit` | Most files in a folder | Refuse a folder with more than | - |
| `advanced.open_folder_limit` empty | No limit | never refuse | - |
| `ui.picker_path_line` | Show path field in the open dialog | Type the path at once | - |
| group | Refresh | While a folder is open | Geeqie; KDE |
| `files.watch` | Refresh on file change | Follow what others change in it | Geeqie |

### Videos

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `videos` | Videos |  | XnView, KDE |
| group | Playback | Playing | VLC; Haruna |
| `plugins.video` | Video playback | Play videos | qimgv |
| `video.at_end` | After a video ends | At a video's end | qimgv "After reaching the end:"; Haruna "Play Next" |
| `video.at_end = next` | Play next | Next file | Haruna |
| `video.at_end = stay` | Stop | Stay there | XnView, Geeqie, gThumb |
| `video.single_ui` | Video controls | Buttons on it | VLC "Controls"; Celluloid "Toggle Controls" |
| `video.single_ui = blik` | blik | blik's | - |
| `video.single_ui = uosc` | mpv or uosc | mpv's or uosc's | - |
| `video.progress` | Show progress bar | Line at the bottom edge | GTK "progress bar" |
| `video.progress = windowed` | In a window | in the window | - |
| `video.progress = fullscreen` | In full screen |  | - |
| `video.progress = always` | Always |  | VLC, darktable, MComix |
| `video.progress = never` | Never |  | XnView, qView, VLC |
| `video.hint` | Show mpv's keys at the first video | Say mpv's keys at the first video | - |

### Video tiles

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `tiles` | Video tiles |  | - |
| group | Tiles | Several videos at once | XnView |
| `video.tiles` | Most tiles at once | At most | - |
| `video.tiles_layout` | Layout |  | Geeqie "Layout"; gThumb "Layout:" |
| `video.tiles_layout = grid` | Grid | all alike | XnView, nomacs, Geeqie |
| `video.tiles_layout = centre` | Large in the centre | a big one in the middle | - |
| `video.tiles_layout = best` | Best fit | the largest possible | XnView, Loupe, Viewnior |
| `video.tiles_layout = mosaic` | Mosaic | no black between them | nomacs, VLC, GIMP |
| `video.tile_sound` | Sound |  | qimgv "Play sounds" |
| `video.tile_sound = focused` | Active tile | One | - |
| `video.tile_sound = all` | All tiles | All of them | - |
| `video.tile_focus` | Activate a tile by | The keys go to a tile by | - |
| `video.tile_focus = pointer` | Hover | The pointer | - |
| `video.tile_focus = click` | Click | A click | darktable, GTK |
| `video.tile_fill` | Other tiles while one is maximized | When one fills the window | GridPlayer "Pause background videos on single mode" |
| `video.tile_fill = pause` | Pause |  | XnView, Geeqie, qView |
| `video.tile_fill = play` | Keep playing | Play on | - |
| `video.tile_outline_secs` | Hide border of the active tile after | Hide the frame of the active one after | GridPlayer "Hide overlay after timeout", "Show overlay border for active video" |
| `video.tile_outline_secs` empty | Never |  | XnView, qView, VLC |
| group | Tile toolbar | Bar of the window | - |
| `video.tiles_bar` | Position | Where | Ristretto; qimgv |
| `video.tiles_bar = bottom` | Bottom | at the bottom | XnView, Loupe, qimgv |
| `video.tiles_bar = top` | Top | at the top | XnView, Loupe, qimgv |
| `video.tiles_bar = left` | Left | at the left | XnView, Loupe, qimgv |
| `video.tiles_bar = right` | Right | at the right | XnView, Loupe, qimgv |
| `video.tiles_bar = off` | Off | no bar | XnView, Geeqie, qimgv |
| `video.tiles_bar_hide_secs` | Hide after | Hide it after | GridPlayer "Hide overlay after timeout" |
| `video.tiles_bar_hide_secs` empty | Never, keeps its place | never, own place | - |
| `video.tiles_close_all_confirm` | Confirm closing all tiles | Ask before all are closed | qimgv "Confirm moving to trash"; Haruna "Confirm Deletion" |
| group | Compare clips | Comparing short clips | XnView "Compare..." |
| `video.clip_framedrop` | Drop late frames | Skip pictures that come late | VLC |
| `video.clip_back_frames_mib` | Video memory for stepping back | Memory for steps back | - |
| `video.clip_back_frames_mib` empty | None |  | XnView, Geeqie, gThumb |

### File handling

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `sorting` | File handling | Move and undo | IrfanView |
| group | Keys 1 to 9 |  | - |
| `targets` | Folders for keys 1 to 9 | Folders behind them | qimgv "Quick move", "Quick copy" |
| `cull.arm_on_start` | Keys active at start | Ready at the start | - |
| group | Companion files | What goes with a picture | XnView |
| `cull.companions` | Companion files | Files that belong to it | XnView |
| `cull.companion_exts` | Extensions of companion files | By these endings | XnView "Companion files" |
| `cull.companion_exts` empty | None |  | XnView, Geeqie, gThumb |
| group | Undo | Taking back | all |
| `undo.depth` | Undo steps | Steps that u can take back | GIMP |
| `edit.undo` | Keep the original for undo | Before a picture is changed | - |
| `edit.undo = trash` | In the trash | old one to the trash | - |
| `edit.undo = memory` | In memory | old one in memory | - |
| `edit.undo = off` | No | keep nothing | XnView, nomacs, Geeqie |
| `edit.undo_memory_mb` | Memory for originals | Memory for old ones | - |

### Editing and export

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `editing` | Editing and export | Edit and export | darktable "editing", "export" |
| group | Rotate | Turning a file | gThumb; qimgv |
| `edit.rotate_keeps_mtime` | Keep file date | Keep the file's time | Geeqie "Write rotation keep date" |
| `edit.jpeg_lossy_fallback` | Allow lossy JPEG rotation | Turn a JPEG with a small loss | - |
| `edit.jpeg_fallback_quality` | JPEG quality for rotation | Its quality then | Geeqie "JPEG quality:" |
| group | Crop | Cutting out | nomacs; qimgv |
| `edit.crop_aspect_ratios` | Aspect ratios | Shapes that shift holds | Geeqie; Loupe |
| `edit.crop_aspect_ratios` empty | None |  | XnView, Geeqie, gThumb |
| `edit.crop_thirds` | Rule of thirds | Lines at the thirds | nomacs; XnView |
| group | Export | Copies made smaller or converted | nomacs; darktable |
| `batch.export_dir` | Output folder | Into the folder | nomacs |
| `batch.export_dir` empty | export, next to the picture | export, beside the picture | - |
| `batch.shrink_size` | Longest side | Longer side of a small copy | XnView |
| `batch.jpeg_quality` | JPEG quality | Quality of JPEG | Geeqie; Viewnior |
| `batch.webp_quality` | WebP quality | Quality of WebP | XnView "WebPQuality" |
| `batch.avif_quality` | AVIF quality | Quality of AVIF | XnView "AvifQuality" |
| `batch.avif_speed` | AVIF speed | Effort for AVIF | XnView "AVIF" |
| `batch.metadata` | Keep metadata | Keep what the photo says of itself | Geeqie "Preserve metadata"; XnView "Keep EXIF" |
| `batch.jobs` | Number of threads | Pictures at the same time | nomacs; VLC |
| `batch.jobs` empty | Automatic | by the processor | XnView, Geeqie, VLC |
| group | Command line | Commands in the terminal | XnView; gThumb |
| `organize.rename_pattern` | Rename pattern | blik rename names a photo | darktable "filename pattern" |
| `organize.rename_pattern` empty |  |  | XnView, nomacs, gThumb |
| `organize.folder_pattern` | Date folder pattern | blik datefolders sorts into | darktable "filename pattern" |
| `organize.folder_pattern` empty |  |  | XnView, nomacs, gThumb |
| `plugins.genre` | {genre} in patterns | {genre} in those names | XnView "Genre" |
| `sheet.theme` | Contact sheet theme | blik sheet looks like | XnView "Contact sheet..."; darktable "contact sheet" |
| `sheet.theme = dark` | Dark |  | XnView, Geeqie, gThumb |
| `sheet.theme = light` | Light |  | Geeqie, gThumb, qimgv |
| `sheet.theme = print` | Print | Paper | XnView, nomacs, Geeqie |
| `sheet.background` | Contact sheet background | Its ground | XnView "Contact sheet..." |
| `sheet.background` empty | From theme | the theme's | GIMP "From Theme" |
| `sheet.ink` | Contact sheet text colour | Its letters | XnView "Contact sheet...", "Text color" |
| `sheet.ink` empty | From theme | the theme's | GIMP "From Theme" |

### Keyboard and mouse

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `keys` | Keyboard and mouse | Keys and mouse | Geeqie "Keyboard"; Haruna "Mouse" |
| group | Keyboard | Keys | Geeqie; GIMP |
| `keys` | Keyboard shortcuts | All keys | nomacs; Loupe |
| group | Mouse |  | Haruna |
| `mouse.click_navigates` | Click goes to the next picture | A click goes to the next picture | - |
| group | Preview | Looking closely | nomacs; qimgv |
| `plugins.lut` | LUT preview | Look through a colour table | darktable "LUT 3D" |
| `plugins.peaking` | Focus peaking | Mark what is sharp | darktable |

### External programs

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `others` | External programs | Other programs | MComix "External commands" |
| group | Open with |  | qimgv; Geeqie |
| `open_with` | Programs | Your programs | XnView |
| group | Links | Links from other programs | XnView |
| `links.folders` | Allowed folders | Folders a link may point into | - |
| `links.folders` empty | None, links are refused | no link is followed | - |
| `links.program` | File manager | Show the file with | GTK "Open With File Manager" |
| `links.program` empty | System default | your file manager | VLC, YACReader |
| group | Clipboard | Copying | Geeqie; GIMP |
| `clipboard.image_command` | Command to copy a picture | Program that takes a picture | KDE "Command to execute" |
| `clipboard.image_command` empty | wl-copy |  | - |
| `clipboard.text_command` | Command to copy a path | Program that takes a path | KDE "Command to execute" |
| `clipboard.text_command` empty | wl-copy |  | - |
| group | Remote control | Steering blik | VLC; XnView |
| `ipc.server` | Start remote control with blik | Other programs may steer it | VLC "Remote control interface"; XnView "Remote Control" |
| `plugins.ipc` | Allow remote control | Allow such a socket at all | VLC "Remote control interface"; XnView "Remote Control" |
| group | URLs | Pictures from the web | qView |
| `plugins.http` | Open URLs | Open http and https | qView |
| `http.max_mb` | Maximum download size | Largest one | - |
| group | Plugins | Small programs inside blik | nomacs; VLC |
| `plugins.wasm` | Enable plugins | Run plugins | nomacs "Plugins"; VLC "Plugins" |

### Performance

| Setting | Name | Before | Called so by |
|---|---|---|---|
| page `speed` | Performance | Speed and memory | YACReader |
| group | Graphics | Drawing | GridPlayer |
| `perf.gpu` | Hardware acceleration | Draw with the graphics card | GIMP |
| `perf.renderer` | Renderer | In this way | GTK; VLC |
| `perf.renderer = glow` | OpenGL |  | VLC |
| `perf.renderer = vulkan` | Vulkan | Vulkan, least memory | - |
| `perf.renderer = vulkan-performance` | Vulkan (more memory) | Vulkan, big blocks | - |
| `perf.renderer = gl` | OpenGL (wgpu) | OpenGL by wgpu | VLC "OpenGL" |
| `perf.renderer = vulkan` | Metal | Metal, least memory | VLC |
| `perf.renderer = vulkan-performance` | Metal (more memory) | Metal, big blocks | - |
| `perf.renderer = dx12` | DirectX 12 |  | - |
| `advanced.jpeg_scaled_first_paint` | Fast preview of large JPEGs | Large JPEGs small first | - |
| group | Memory |  | GIMP; darktable |
| `perf.cache_mb` | Preload cache | For pictures read ahead | qView "Preloading:"; Geeqie "Images to preload:" |
| `perf.decode_max_mb` | Maximum picture size | Largest single picture | qimgv "Memory allocation limit per image, MB:" |
| group | Thumbnails | Small pictures of the grid | nomacs; gThumb |
| `perf.thumb_workers` | Thumbnail threads | Made at the same time | nomacs |
| `perf.thumb_cache` | Cache thumbnails | Keep them on the disk | Geeqie |
| group | Logging | When something is wrong | nomacs; GridPlayer |
| `log.events` | Write log file | Write down what happens | GridPlayer "Open log file" |

## Submenus

| Name | Before | Called so by |
|---|---|---|
| Animation and video |  | - |
| Brightness and contrast |  | - |
| Collage |  | - |
| Comic pages | Pages | - |
| Compare |  | XnView |
| Compare clips | Clip screens | - |
| Copy to |  | XnView, qimgv, KDE |
| Export | Make copies | XnView, nomacs, VLC |
| Filter |  | XnView, nomacs, Geeqie |
| Folder tree |  | PCManFM |
| Icon |  | XnView, Geeqie, GIMP |
| Move to |  | XnView, qimgv, KDE |
| Select | More marks | XnView, Geeqie, qimgv |
| Slideshow |  | XnView, nomacs, Geeqie |
| Sort by | Order | XnView, VLC, darktable |
| Theme |  | XnView, qimgv, darktable |
| Tile toolbar | Tiles' bar | - |
| Toolbars | Bars | nomacs, MComix |
| Video tiles |  | - |
| Zoom |  | XnView, nomacs, Geeqie |

## Buttons of the compare and the collage toolbar

| Name | Before | Called so by |
|---|---|---|
| Close | done | nomacs, Geeqie, gThumb |
| Swap |  | nomacs, GIMP |
| Hold to switch | hold: the other one | - |
| Stacked |  | - |
| Synchronize zoom | zoom together | nomacs "Synchronize View" |
| Pin | keep as a pane | XnView |
| Close pane | drop | XnView "Close View" |
| Rows |  | gThumb, VLC |
| Grid |  | XnView, nomacs, Geeqie |
| Columns |  | XnView, gThumb, VLC |
| One large |  | - |
| Slideshow |  | XnView, nomacs, Geeqie |
| Whole pages |  | - |

## Buttons and fields of the settings window

| Name | Before | Called so by |
|---|---|---|
| Default | none of your own | nomacs, Geeqie, VLC |
| None | none of your own | XnView, Geeqie, gThumb |
| custom | of your own | XnView, nomacs, Geeqie |
| Modified only | Only what I changed | GTK "Modified" |
| Restart required | next start | qView "Restart Required" |
| Search settings | Search all settings | - |
| Search shortcuts | Search all keys | GTK |
| Reset page | Defaults of this page | - |
| Reset search results | Defaults of those found | - |
| Reset all | All defaults; All as at first; All from the theme | VLC |
| Open config file | Open the file | - |
| Browse... | Choose | XnView, nomacs, gThumb |
| Add program... | One more program | - |
| Other program... | Another one, written by hand | qView "Choose Application" |
| New program | A new program | - |
| Name |  | XnView, nomacs, Geeqie |
| Command | Starts | Geeqie, qimgv, Haruna |
| Opens | Gets | - |
| Original file | the picture | - |
| Copy | a copy | XnView, nomacs, Geeqie |
| PNG copy | a copy as PNG | - |
| Move up | Up | XnView, Geeqie, darktable |
| Move down | Down | XnView, Geeqie, darktable |
| Remove | Take it out; Take it away | XnView, Geeqie, gThumb |
| Shortcuts in | While you see | - |
| Press the new key | the key you press now | - |
| Esc cancels | Esc: as it was | - |
| Go to it | Show it there | - |
| Change | Another key for it | XnView, VLC, KDE |
| Reassign | Take it | Haruna, KDE |
| Other key | Another key | - |
| Hue | Colour | XnView, nomacs, gThumb |
| Saturation | Strength | XnView, nomacs, Geeqie |
| Lightness | Light | XnView, gThumb, darktable |

## Custom colours

| Colour | Name | Before | Called so by |
|---|---|---|---|
| `colors.background` | Background colour | Behind the picture | XnView "Background color"; nomacs "Background Color" |
| `colors.grid_background` | Grid background | Behind the grid | XnView "Background color" |
| `colors.panel_background` | Toolbars, menus and dialogs | Bars, menus and boxes | - |
| `colors.accent` | Accent colour | Where you are | qimgv |
| `colors.mark` | Selected pictures | Marked pictures | - |
| `colors.alert` | Warnings | What needs you | VLC, GIMP |
| `colors.ok` | Success messages | What went well | - |
| `colors.armed` | Keys 1 to 9 active | Keys 1 to 9 are ready | - |
| `colors.text` | Text colour | Words | XnView, qimgv, VLC |
| `colors.dim_text` | Secondary text | Words beside them | - |
| `colors.faint_text` | Hint text | Hints | - |
| `colors.tree_other_fs` | Folder on another disk | A folder on another disk | - |
| `colors.tree_unreadable` | Folder without permission | A folder you may not read | - |
| `colors.tree_gone` | Missing folder | A folder that is gone | - |
| `colors.tree_cursor_idle` | Focus border while inactive | The frame while the keys are elsewhere | - |
