//! Backdrop blurs in a partial frame. A blur reads what is drawn before it within its rect plus
//! its reach (`backdrop_blur::plan_region`) and paints inside its rect. It paints what the kept
//! frame already holds when no armed rectangle reaches its rect, and either no armed rectangle
//! reaches its reach or nothing drawn up to it changed since the kept frame (`same` leading
//! instances, `Renderer::held_prefix`): the rectangles can then be redrawn around it. A caret
//! blinking under a frosted toolbar is the second case: it is drawn after the toolbar's blur.

use super::super::backdrop_blur::plan_region;
use super::*;

impl Renderer {
    /// [`Self::redraws_in_place`] for a frame that redraws only `rects`, the first `same`
    /// instances unchanged since the kept frame: backdrop blurs that the rectangles don't change
    /// stay as the kept frame holds them.
    pub(super) fn redraws_in_place_within(&self, slots: bool, rects: Option<(&[[u32; 4]], usize)>) -> Result<(), &'static str> {
        let blurs_clear = rects.is_some_and(|(r, same)| self.backdrop_blurs_kept(r, same));
        let backdrop = |i: &Instance| i.kind() == Some(Kind::BackdropBlur) || i.params[0] != 0.0;
        let mut effects = self.effects.iter().map(|(_, i)| i).filter(|i| !(blurs_clear && i.kind() == Some(Kind::BackdropBlur)));
        if effects.clone().next().is_some() && !(slots && !effects.any(backdrop)) { return Err("effect"); }
        self.in_place_besides_effects(blurs_clear)
    }

    /// Whether every backdrop blur this frame draws straight into the window and paints what the
    /// kept frame holds after `rects` (`[x, y, width, height]` each, target pixels) are redrawn.
    fn backdrop_blurs_kept(&self, rects: &[[u32; 4]], same: usize) -> bool {
        let [w, h] = self.target_frame(None).1;
        self.effects.iter().filter(|(_, i)| i.kind() == Some(Kind::BackdropBlur)).all(|(at, i)| {
            // Inside an isolated layer its pixels land in the layer's target, not the kept frame.
            let in_window = matches!(self.effect_target(*at), Some((None, _)));
            let Some(plan) = plan_region(i, (w, h)) else { return in_window };
            let rect = [i.rect[0], i.rect[1], i.rect[0] + i.rect[2], i.rect[1] + i.rect[3]];
            let reads_same = (*at as usize) < same;
            in_window && rects.iter().all(|&r| !touches(rect, r) && (reads_same || !touches(plan.region, r)))
        })
    }
}

/// Whether `region` (`[x0, y0, x1, y1]`, fractional) reaches any pixel of `rect` (`[x, y, width, height]`).
pub(super) fn touches(region: [f32; 4], [x, y, w, h]: [u32; 4]) -> bool {
    let (x0, y0, x1, y1) = (x as f32, y as f32, x.saturating_add(w) as f32, y.saturating_add(h) as f32);
    region[0] < x1 && x0 < region[2] && region[1] < y1 && y0 < region[3]
}
