// Spike S32 (T-262): libav decodes on vaapi, libplacebo maps each frame by dmabuf and renders it into a GL
// texture of eframe's own glow context (DESIGN 32, pieces 2 and 3). A C shim because pl_map_avframe_ex is
// inline C in libplacebo/utils/libav.h. Spike code: never promoted.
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

void s32_clip_info(struct s32_clip *c, int *w, int *h, double *fps)
{
    AVStream *st = c->fmt->streams[c->stream];
    AVRational r = st->avg_frame_rate.num ? st->avg_frame_rate : st->r_frame_rate;
    *w = st->codecpar->width;
    *h = st->codecpar->height;
    *fps = av_q2d(r);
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

// Render frame f into GL texture `tex` (w x h, RGBA8). mode 0: a compare screen (an SDR monitor's BT.709 /
// BT.1886, libplacebo's default params, HDR tone-mapped with its peak detection). mode 1: mpv's unscaled
// `screenshot-to-file video` on gpu-next (vo_gpu_next.c video_screenshot, mpv 0.42): target sRGB, an SDR
// frame's max_luma cleared, peak detection not delayed, the renderer's state fresh; bilinear scalers and no
// dither, as mpv's --scale=bilinear --cscale=bilinear --dscale=bilinear --dither-depth=no.
// *planes: the frame's planes; *dmabuf: how many of them came in as an imported dmabuf (no CPU copy: the
// map gets no backing textures, so an upload has nowhere to go and fails). *ms: the CPU time of the call.
int s32_render(struct s32_gl *g, struct s32_view *v, AVFrame *f, unsigned tex, int w, int h, int mode,
               int *planes, int *dmabuf, double *ms)
{
    double t0 = now_ms();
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
        .color = mode == 1 ? pl_color_space_srgb : pl_color_space_monitor,
    };
    struct pl_render_params p = pl_render_default_params;
    struct pl_peak_detect_params peak = pl_peak_detect_default_params;
    if (mode == 1) {
        p.upscaler = &pl_filter_bilinear;
        p.downscaler = &pl_filter_bilinear;
        p.plane_upscaler = &pl_filter_bilinear;
        p.plane_downscaler = &pl_filter_bilinear;
        p.dither_params = NULL;
        p.sigmoid_params = NULL;
        // S32_NO_BUILTIN: shader-computed scalers instead of the GPU's own bilinear sampling (RESULTS.md)
        p.disable_builtin_scalers = getenv("S32_NO_BUILTIN") != NULL;
        peak.allow_delayed = false;
        p.peak_detect_params = &peak;
        if (!pl_color_transfer_is_hdr(img.color.transfer))
            img.color.hdr.max_luma = 0;
        // S32_CHROMA_LEFT: the chroma location mpv guesses for an untagged 4:2:0 frame (CL=mpeg2/4/h264)
        if (getenv("S32_CHROMA_LEFT"))
            pl_frame_set_chroma_location(&img, PL_CHROMA_LEFT);
        // S32_SRC_BLACK=NITS: the source's black level given, not inferred from a 1000:1 contrast (RESULTS.md)
        if (getenv("S32_SRC_BLACK"))
            img.color.hdr.min_luma = strtof(getenv("S32_SRC_BLACK"), NULL);
        pl_renderer_flush_cache(v->rr);
    }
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
