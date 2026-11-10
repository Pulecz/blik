/* S7 reader A: the system LibRaw. Opens a buffer, picks the largest JPEG of its thumbnail list,
 * unpacks it and hands back a malloc'd copy of its bytes, its size and LibRaw's flip. */
#include <libraw/libraw.h>
#include <stdlib.h>
#include <string.h>

int s7_libraw_preview(const void *buf, size_t len, unsigned char **out, size_t *out_len,
                      int *w, int *h, int *flip, int *count)
{
    libraw_data_t *lr = libraw_init(0);
    if (!lr)
        return -100;
    int r = libraw_open_buffer(lr, buf, len);
    if (r) {
        libraw_close(lr);
        return r;
    }
    *flip = lr->sizes.flip;
    *count = lr->thumbs_list.thumbcount;
    int best = -1;
    long best_px = 0;
    for (int i = 0; i < lr->thumbs_list.thumbcount; i++) {
        libraw_thumbnail_item_t *t = &lr->thumbs_list.thumblist[i];
        long px = (long)t->twidth * t->theight;
        if (t->tformat == LIBRAW_INTERNAL_THUMBNAIL_JPEG && px > best_px) {
            best_px = px;
            best = i;
        }
    }
    r = best >= 0 ? libraw_unpack_thumb_ex(lr, best) : libraw_unpack_thumb(lr);
    if (r) {
        libraw_close(lr);
        return r;
    }
    if (lr->thumbnail.tformat != LIBRAW_THUMBNAIL_JPEG) {
        libraw_close(lr);
        return -101;
    }
    *out_len = lr->thumbnail.tlength;
    *out = malloc(*out_len);
    memcpy(*out, lr->thumbnail.thumb, *out_len);
    *w = lr->thumbnail.twidth;
    *h = lr->thumbnail.theight;
    libraw_close(lr);
    return 0;
}
