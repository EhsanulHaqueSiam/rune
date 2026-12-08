//! Partial frames for hosts that draw through `host_step::draw_ui` without a window of their own:
//! an Android page and an embedded `LayerHost` (iOS, or an app's own Android view). Like a
//! desktop window (`window/host/render.rs`), a frame redraws only the rectangles whose instances
//! changed into the renderer's kept frame (`render::damaged`) and copies that into the drawable;
//! the drawable is always written whole, so the swap chain needs no dirty rectangles.

use crate::render::{Gpu, Renderer};
use crate::runtime::RuntimeCore;
use crate::window::damage::{Damage, GlyphAtlas, Plan};

/// The drawable a frame draws into.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Target {
    pub(crate) size: (u32, u32),
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) usage: wgpu::TextureUsages,
    /// The surface's configuration count: a new one draws its first frame whole.
    pub(crate) swap: u64,
}

/// What one renderer drew last, so its next frame redraws only what changed. Owned beside the
/// renderer: its kept frame and these instances describe the same picture.
#[derive(Default)]
pub(crate) struct PartialFrames {
    damage: Damage,
}

impl PartialFrames {
    /// Arms `renderer` to redraw only what changed since the frame it drew last, before
    /// `draw_ui`. `whole` says why this frame draws all of it anyway (a compositor, an alpha pass).
    /// The renderer still draws whole when anything but the instances moved pixels there
    /// (`Renderer::redraws_in_place`).
    pub(crate) fn arm(&mut self, renderer: &mut Renderer, gpu: &Gpu, rt: &RuntimeCore, target: Target, whole: Option<&'static str>) {
        // An image's pixels changed where its instances didn't.
        let whole = whole.or_else(|| rt.images.pages.iter().any(|p| p.dirty.is_some()).then_some("image"));
        renderer.arm_for_compositor(false);
        let atlas = GlyphAtlas::of(&rt.text.atlas);
        if let Plan::Part { draw, .. } = self.damage.plan(&rt.instances, target.size, rt.clear_color(), target.swap, atlas, whole.is_none()) {
            let copy_dst = crate::render::damage_restore_via_copy(target.usage, gpu.backend());
            renderer.arm_damage_culled(&gpu.device, &gpu.queue, &rt.instances, &draw, rt.clear_color(), target.size, target.format, copy_dst);
        }
    }

    /// After every frame, armed or not: a frame drawn whole any other way leaves the kept frame behind.
    pub(crate) fn finish(renderer: &Renderer) {
        let _ = renderer.damage_drawn();
    }
}
