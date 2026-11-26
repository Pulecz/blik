// Spike S33 (T-263): S32's shim (spikes/libplacebo_glow, spike to spike), with an exact seek and the clip's
// duration, for N clips on one clock (DESIGN 32 piece 4). libav decodes on vaapi, libplacebo maps each frame by
// dmabuf and renders it into a GL texture of eframe's own glow context. Spike code: never promoted.
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/hwcontext.h>
#include <libavutil/pixdesc.h>
#include <libplacebo/filters.h>
#include <libplacebo/log.h>
#include <libplacebo/opengl.h>
#include <libplacebo/renderer.h>
#define PL_LIBAV_IMPLEMENTATION 1
#include <libplacebo/utils/libav.h>

#define GL_RGBA8 0x8058

struct s32_clip {
    AVFormatContext *fmt;
    AVCodecContext *dec;
    AVBufferRef *hw;
    AVPacket *pkt;
    int stream;
    int eof_sent;
    double tb;
};

struct s32_gl {
    pl_log log;
    pl_opengl gl;
    pl_gpu gpu;
};

struct s32_view {
    pl_renderer rr;
    pl_tex wrap;
    unsigned tex;
    int w, h;
};

void s32_clip_close(struct s32_clip *c)
{
    if (!c)
        return;
    av_packet_free(&c->pkt);
    avcodec_free_context(&c->dec);
    avformat_close_input(&c->fmt);
    av_buffer_unref(&c->hw);
    free(c);
}

// vaapi or nothing: a software format would be a CPU path, so the open fails loudly instead
static enum AVPixelFormat pick_vaapi(AVCodecContext *ctx, const enum AVPixelFormat *fmts)
{
    (void) ctx;
    for (const enum AVPixelFormat *p = fmts; *p != AV_PIX_FMT_NONE; p++)
        if (*p == AV_PIX_FMT_VAAPI)
            return *p;
    fprintf(stderr, "shim: the decoder offers no vaapi format\n");
    return AV_PIX_FMT_NONE;
}

struct s32_clip *s32_clip_open(const char *path)
{
    struct s32_clip *c = calloc(1, sizeof(*c));
    const AVCodec *codec = NULL;
    if (avformat_open_input(&c->fmt, path, NULL, NULL) < 0 || avformat_find_stream_info(c->fmt, NULL) < 0)
        goto fail;
    c->stream = av_find_best_stream(c->fmt, AVMEDIA_TYPE_VIDEO, -1, -1, &codec, 0);
    if (c->stream < 0)
        goto fail;
    AVStream *st = c->fmt->streams[c->stream];
    c->tb = av_q2d(st->time_base);
    c->dec = avcodec_alloc_context3(codec);
    if (avcodec_parameters_to_context(c->dec, st->codecpar) < 0)
        goto fail;
    c->dec->pkt_timebase = st->time_base;
    if (av_hwdevice_ctx_create(&c->hw, AV_HWDEVICE_TYPE_VAAPI, NULL, NULL, 0) < 0) {
        fprintf(stderr, "shim: no vaapi device\n");
        goto fail;
    }
    c->dec->hw_device_ctx = av_buffer_ref(c->hw);
    c->dec->get_format = pick_vaapi;
    // frames held by the queue and the two kept for the GPU's reads, beyond the decoder's own references
    c->dec->extra_hw_frames = 12;
    if (avcodec_open2(c->dec, codec, NULL) < 0)
        goto fail;
    c->pkt = av_packet_alloc();
    return c;
fail:
    fprintf(stderr, "shim: cannot open the clip\n");
    s32_clip_close(c);
    return NULL;
}

void s32_clip_info(struct s32_clip *c, int *w, int *h, double *fps, double *dur)
{
    AVStream *st = c->fmt->streams[c->stream];
    AVRational r = st->avg_frame_rate.num ? st->avg_frame_rate : st->r_frame_rate;
    *w = st->codecpar->width;
    *h = st->codecpar->height;
    *fps = av_q2d(r);
    *dur = c->fmt->duration / (double) AV_TIME_BASE;
}

// To the keyframe at or before `pts`; the caller drops the frames before its target (an exact seek)
int s32_clip_seek(struct s32_clip *c, double pts)
{
    int64_t ts = (int64_t) (pts / c->tb + 0.5);
    if (av_seek_frame(c->fmt, c->stream, ts, AVSEEK_FLAG_BACKWARD) < 0) {
        fprintf(stderr, "shim: seek to %.3f failed\n", pts);
        return -1;
    }
    avcodec_flush_buffers(c->dec);
    c->eof_sent = 0;
    return 0;
}

// The next frame in presentation order, NULL at the end. *vaapi: the frame is a vaapi surface.
AVFrame *s32_clip_next(struct s32_clip *c, double *pts, int *vaapi)
{
    AVFrame *f = av_frame_alloc();
    for (;;) {
        int r = avcodec_receive_frame(c->dec, f);
        if (r == 0) {
            int64_t t = f->best_effort_timestamp != AV_NOPTS_VALUE ? f->best_effort_timestamp : f->pts;
            *pts = t * c->tb;
            *vaapi = f->format == AV_PIX_FMT_VAAPI;
            return f;
        }
        if (r == AVERROR_EOF || c->eof_sent)
            break;
        if (r != AVERROR(EAGAIN)) {
            fprintf(stderr, "shim: decode error %d\n", r);
            break;
        }
        if (av_read_frame(c->fmt, c->pkt) < 0) {
            avcodec_send_packet(c->dec, NULL);
            c->eof_sent = 1;
            continue;
        }
        if (c->pkt->stream_index == c->stream && avcodec_send_packet(c->dec, c->pkt) < 0)
            fprintf(stderr, "shim: send_packet failed\n");
        av_packet_unref(c->pkt);
    }
    av_frame_free(&f);
    return NULL;
}

void s32_frame_free(AVFrame *f)
{
    av_frame_free(&f);
}

// libplacebo on the context current on this thread: eframe's (its EGL display and context, opengl.h)
struct s32_gl *s32_gl_create(void *get_proc_addr, void *egl_display, void *egl_context, int verbose)
{
    struct s32_gl *g = calloc(1, sizeof(*g));
    g->log = pl_log_create(PL_API_VER, pl_log_params(.log_cb = pl_log_color,
                                                     .log_level = verbose ? PL_LOG_DEBUG : PL_LOG_WARN));
    g->gl = pl_opengl_create(g->log, pl_opengl_params(.get_proc_addr = (pl_voidfunc_t (*)(const char *)) get_proc_addr,
                                                      .egl_display = egl_display, .egl_context = egl_context));
    if (!g->gl) {
        fprintf(stderr, "shim: pl_opengl_create failed\n");
        pl_log_destroy(&g->log);
        free(g);
        return NULL;
    }
    g->gpu = g->gl->gpu;
    printf("spike: libplacebo %s, GL %d.%d, glsl %d%s, dmabuf import %s\n", pl_version(), g->gl->major,
           g->gl->minor, g->gpu->glsl.version, g->gpu->glsl.gles ? " es" : "",
           (g->gpu->import_caps.tex & PL_HANDLE_DMA_BUF) ? "yes" : "no");
    fflush(stdout);
    return g;
}

struct s32_view *s32_view_create(struct s32_gl *g)
{
    struct s32_view *v = calloc(1, sizeof(*v));
    v->rr = pl_renderer_create(g->log, g->gpu);
    return v;
}

static double now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

// Render frame f into GL texture `tex` (w x h, RGBA8) as a compare screen: an SDR monitor's BT.709 / BT.1886,
// libplacebo's default params (S32's mode 0). `mode` is unused here.
// *planes: the frame's planes; *dmabuf: how many of them came in as an imported dmabuf (no CPU copy: the
// map gets no backing textures, so an upload has nowhere to go and fails). *ms: the CPU time of the call.
int s32_render(struct s32_gl *g, struct s32_view *v, AVFrame *f, unsigned tex, int w, int h, int mode,
               int *planes, int *dmabuf, double *ms)
{
    double t0 = now_ms();
    (void) mode;
    if (!v->wrap || v->tex != tex || v->w != w || v->h != h) {
        pl_tex_destroy(g->gpu, &v->wrap);
        v->wrap = pl_opengl_wrap(g->gpu, pl_opengl_wrap_params(.texture = tex, .width = w, .height = h,
                                                               .iformat = GL_RGBA8));
        if (!v->wrap) {
            fprintf(stderr, "shim: pl_opengl_wrap failed\n");
            return -1;
        }
        v->tex = tex;
        v->w = w;
        v->h = h;
    }
    struct pl_frame img;
    if (!pl_map_avframe_ex(g->gpu, &img, pl_avframe_params(.frame = f, .tex = NULL))) {
        fprintf(stderr, "shim: pl_map_avframe_ex failed (format %s)\n", av_get_pix_fmt_name(f->format));
        return -1;
    }
    *planes = img.num_planes;
    *dmabuf = 0;
    for (int i = 0; i < img.num_planes; i++)
        *dmabuf += img.planes[i].texture && img.planes[i].texture->params.import_handle == PL_HANDLE_DMA_BUF;
    struct pl_frame target = {
        .num_planes = 1,
        .planes[0] = {.texture = v->wrap, .components = 4, .component_mapping = {0, 1, 2, 3}},
        .repr = pl_color_repr_rgb,
        .color = pl_color_space_monitor,
    };
    struct pl_render_params p = pl_render_default_params;
    bool ok = pl_render_image(v->rr, &img, &target, &p);
    pl_unmap_avframe(g->gpu, &img);
    *ms = now_ms() - t0;
    if (!ok)
        fprintf(stderr, "shim: pl_render_image failed\n");
    return ok ? 0 : -1;
}

// The frame's colour tags as libplacebo reads them (for RESULTS.md)
void s32_frame_describe(AVFrame *f, char *out, int n)
{
    snprintf(out, n, "%dx%d sw %s primaries %s trc %s matrix %s range %s", f->width, f->height,
             f->hw_frames_ctx ? av_get_pix_fmt_name(((AVHWFramesContext *) f->hw_frames_ctx->data)->sw_format) : "-",
             av_color_primaries_name(f->color_primaries), av_color_transfer_name(f->color_trc),
             av_color_space_name(f->colorspace), av_color_range_name(f->color_range));
}

void s32_gpu_finish(struct s32_gl *g)
{
    pl_gpu_finish(g->gpu);
}

// S33_DERIVE arm: the vaapi frame mapped to its DRM PRIME dmabuf here, on the decoder's thread (the map syncs
// the surface: its decode has finished), as libplacebo's own pl_map_avframe_derived does; the window thread
// then only imports it. The mapped frame holds the vaapi surface. NULL on a failure.
AVFrame *s33_derive(AVFrame *f)
{
    AVFrame *d = av_frame_alloc();
    d->width = f->width;
    d->height = f->height;
    d->format = AV_PIX_FMT_DRM_PRIME;
    d->hw_frames_ctx = av_buffer_ref(f->hw_frames_ctx);
    if (av_hwframe_map(d, f, AV_HWFRAME_MAP_READ | AV_HWFRAME_MAP_DIRECT) < 0 || av_frame_copy_props(d, f) < 0) {
        fprintf(stderr, "shim: derive to DRM PRIME failed\n");
        av_frame_free(&d);
        return NULL;
    }
    av_frame_free(&f);
    return d;
}
