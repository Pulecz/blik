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
// BT.1886, libplacebo's default params). mode 1 (S32b): mpv 0.42's unscaled `screenshot-to-file video` on
// gpu-next WITH MPV'S DEFAULT OPTIONS, copied from vo_gpu_next.c v0.42.0: `pars` starts as libplacebo's
// `pl_render_default_params` (pl_options_alloc), `update_render_options` sets the fields below from
// gl_video_opts_def (video/out/gpu/video.c v0.42.0) and gl_next_conf's defaults, `update_options` the neutral
// equalizer, and `video_screenshot` turns the frame mixer and delayed peak detection off, clears an SDR
// frame's max_luma and renders to an sRGB target.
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
    struct pl_color_map_params cmap = pl_color_map_default_params;
    struct pl_sigmoid_params sig = pl_sigmoid_default_params;
    struct pl_dither_params dith = pl_dither_default_params;
    struct pl_filter_config up = pl_filter_lanczos, down = pl_filter_hermite, cup = pl_filter_lanczos;
    if (mode == 1) {
        // update_render_options (vo_gpu_next.c:2863-2990), each line from mpv 0.42's default option
        p.background_color[0] = p.background_color[1] = p.background_color[2] = 0; // background-color #000000
        p.background_transparency = 0;                                            // its alpha 255
        p.skip_anti_aliasing = false;           // correct-downscaling=yes
        p.disable_linear_scaling = false;       // linear-downscaling=yes
        p.disable_fbos = false;                 // dumb-mode=auto
        p.background = PL_CLEAR_TILES;          // background=tiles
        p.border = PL_CLEAR_COLOR;              // border-background=color
        p.blur_radius = 16.0f;                  // background-blur-radius=16
        p.tile_size = 16 * 2;                   // background-tile-size=16
        for (int i = 0; i < 3; i++) {
            p.tile_colors[0][i] = 237 / 255.0f;
            p.tile_colors[1][i] = 222 / 255.0f;
        }
        p.corner_rounding = 0;                  // corner-rounding=0
        p.correct_subpixel_offsets = false;     // scaler-resizes-only=yes
        // map_scaler: scale=lanczos, dscale=hermite, cscale inherits scale; the preset's config with
        // clamp from the option (0), window "preferred" (the preset's own), antiring / blur / taper unset
        up.clamp = 0;
        down.clamp = 0;
        cup.clamp = 0;
        p.upscaler = &up;
        p.downscaler = &down;
        p.plane_upscaler = &cup;
        p.frame_mixer = NULL;                   // interpolation=no (and video_screenshot sets NULL)
        p.deband_params = NULL;                 // deband=no
        sig.center = 0.75f;                     // sigmoid-upscaling=yes, center 0.75, slope 6.5
        sig.slope = 6.5f;
        p.sigmoid_params = &sig;
        peak.smoothing_period = 20.0f;          // hdr-compute-peak=auto (>= 0: on), hdr-peak-decay-rate=20
        peak.scene_threshold_low = 1.0f;
        peak.scene_threshold_high = 3.0f;
        peak.percentile = 0.0f;                 // hdr-peak-percentile=0
        peak.allow_delayed = false;             // video_screenshot
        p.peak_detect_params = &peak;
        // S32B_NO_PEAK: no peak detection, as mpv's --hdr-compute-peak=no (RESULTS.md: placing the HDR gap)
        if (getenv("S32B_NO_PEAK"))
            p.peak_detect_params = NULL;
        cmap.tone_mapping_function = &pl_tone_map_auto; // tone-mapping=auto
        cmap.tone_constants = (struct pl_tone_map_constants) { PL_TONE_MAP_CONSTANTS };
        cmap.inverse_tone_mapping = false;
        cmap.contrast_recovery = 0.0f;          // hdr-contrast-recovery=0
        cmap.visualize_lut = false;
        cmap.contrast_smoothness = 3.5f;
        cmap.gamut_mapping = pl_color_map_default_params.gamut_mapping; // gamut-mapping-mode=auto
        cmap.mastering_clip = 1.0f;
        cmap.film_strength = 0.3f;
        p.color_map_params = &cmap;
        dith.method = PL_DITHER_BLUE_NOISE;     // dither=fruit, dither-size-fruit=6, temporal-dither=no;
        dith.lut_size = 6;                      // dither-depth=auto keeps the dither params
        dith.temporal = false;
        p.dither_params = &dith;
        p.error_diffusion = NULL;
        p.color_adjustment = &pl_color_adjustment_neutral; // update_options: the equalizer at its defaults
        p.lut = NULL;
        p.num_hooks = 0;
        // video_screenshot
        p.skip_caching_single_frame = true;
        p.preserve_mixing_cache = false;
        if (!pl_color_transfer_is_hdr(img.color.transfer))
            img.color.hdr.max_luma = 0;
        pl_renderer_flush_cache(v->rr);
        // the frame's HDR description as libplacebo maps it, beside mpv's video-params (RESULTS.md)
        const struct pl_hdr_metadata *m = &img.color.hdr;
        printf("spike: hdr min_luma %.4f max_luma %.1f max_cll %.1f max_fall %.1f scene_max %.1f %.1f %.1f "
               "scene_avg %.3f max_pq_y %.4f avg_pq_y %.4f white %.4f %.4f\n", m->min_luma, m->max_luma,
               m->max_cll, m->max_fall, m->scene_max[0], m->scene_max[1], m->scene_max[2], m->scene_avg,
               m->max_pq_y, m->avg_pq_y, m->prim.white.x, m->prim.white.y);
        fflush(stdout);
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
