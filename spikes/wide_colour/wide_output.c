/* Spike S36: preloaded into the spike's own headless sway. A headless output says it takes BT.2020 and PQ (hdr on)
 * and names Display P3 as its own primaries (color_profile --device-primaries), so sway's real renderer path for a
 * wide screen runs with no such screen. The backend itself is told nothing of the image description. */
#define _GNU_SOURCE
#define WLR_USE_UNSTABLE
#include <dlfcn.h>
#include <stdbool.h>
#include <wlr/backend/headless.h>
#include <wlr/interfaces/wlr_output.h>
#include <wlr/types/wlr_output.h>

static const struct wlr_output_impl *real;
static struct wlr_output_impl wide;
static const struct wlr_color_primaries p3 = {
	{0.680f, 0.320f}, {0.265f, 0.690f}, {0.150f, 0.060f}, {0.3127f, 0.3290f},
};

static struct wlr_output_state without(const struct wlr_output_state *s) {
	struct wlr_output_state c = *s;
	c.committed &= ~WLR_OUTPUT_STATE_IMAGE_DESCRIPTION;
	return c;
}
static bool test(struct wlr_output *o, const struct wlr_output_state *s) {
	struct wlr_output_state c = without(s);
	o->impl = real;  /* the backend checks that the output is its own */
	bool ok = !real->test || real->test(o, &c);
	o->impl = &wide;
	return ok;
}
static bool commit(struct wlr_output *o, const struct wlr_output_state *s) {
	struct wlr_output_state c = without(s);
	o->impl = real;
	bool ok = real->commit(o, &c);
	o->impl = &wide;
	return ok;
}
static void destroy(struct wlr_output *o) {
	o->impl = real;
	real->destroy(o);
}

bool wlr_output_init_render(struct wlr_output *o, struct wlr_allocator *a, struct wlr_renderer *r) {
	bool (*next)(struct wlr_output *, struct wlr_allocator *, struct wlr_renderer *) =
		dlsym(RTLD_NEXT, "wlr_output_init_render");
	if (wlr_output_is_headless(o)) {
		o->supported_primaries = WLR_COLOR_NAMED_PRIMARIES_SRGB | WLR_COLOR_NAMED_PRIMARIES_BT2020;
		o->supported_transfer_functions =
			WLR_COLOR_TRANSFER_FUNCTION_GAMMA22 | WLR_COLOR_TRANSFER_FUNCTION_ST2084_PQ;
		o->default_primaries = &p3;
		real = o->impl;
		wide = *real;
		wide.test = test;
		wide.commit = commit;
		wide.destroy = destroy;
		o->impl = &wide;
	}
	return next(o, a, r);
}

