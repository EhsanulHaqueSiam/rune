//! Partial frames with a backdrop blur on screen: a frame that changes nothing the blur reads or
//! paints redraws only what changed and keeps the blur as the kept frame holds it; one that
//! changes something the blur reads draws whole. Either way the picture is the whole frame's.
use super::blur::touches;
use super::*;
use crate::{Color, Cx, El, Env, Runtime, el, oklch, row};

const SIZE: (u32, u32) = (240, 160);
/// The swatch, far from the bar (the bar's reach is 32 px past its rect, 10..40 high).
const SWATCH: [u32; 4] = [180, 110, 40, 40];
/// Below the bar's rect and inside its reach.
const NEAR: [u32; 4] = [100, 46, 10, 10];

#[derive(Clone, Copy)]
struct Scene { hue: f32, under: f32, before: f32, after: f32 }

const FIRST: Scene = Scene { hue: 30.0, under: 150.0, before: 60.0, after: 60.0 };

fn view(s: &Scene, _: &mut Cx<Scene>) -> El {
    // Stripes for the bar to blur, one of them (`under`) changing beneath it.
    let stripes = row().absolute(0.0, 0.0).w_full().h(60.0)
        .children((0..12).map(|i| el().w(20.0).h_full().fill(oklch(0.6, 0.15, if i == 5 { s.under } else { i as f32 * 30.0 }))));
    let dot = |hue: f32| el().absolute(NEAR[0] as f32, NEAR[1] as f32).size(NEAR[2] as f32, NEAR[3] as f32).fill(oklch(0.8, 0.1, hue));
    let bar = el().absolute(20.0, 10.0).size(200.0, 30.0).radius(8.0).backdrop_blur(10.0).fill(Color { r: 0.1, g: 0.1, b: 0.1, a: 0.3 });
    let swatch = el().absolute(190.0, 120.0).size(20.0, 20.0).fill(oklch(0.7, 0.15, s.hue));
    el().w_full().h_full().fill(Color { r: 0.12, g: 0.12, b: 0.14, a: 1.0 })
        .child(stripes).child(dot(s.before)).child(bar).child(dot(s.after)).child(swatch)
}

/// Draws `rt`'s frame with `rects` armed as a host arms them, before `prepare_ui` (none: whole),
/// and returns its pixels.
fn frame(gpu: &Gpu, renderer: &mut Renderer, rt: &mut Runtime<Scene>, rects: Option<&[[u32; 4]]>) -> (Vec<u8>, Drawn) {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("blur damage target"),
        size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: OFFSCREEN_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let readback = rune_staging::Readback::new(&gpu.device, "blur damage readback", SIZE.0, SIZE.1, 4);
    let clear = rt.clear_color();
    if let Some(rects) = rects {
        renderer.arm_damage_culled(&gpu.device, &gpu.queue, &rt.instances, rects, clear, SIZE, OFFSCREEN_FORMAT, true);
    }
    renderer.set_fade_stops(rt.fade_stops());
    renderer.prepare_ui(&gpu.device, &gpu.queue, &mut rt.text.atlas, &rt.instances, SIZE);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&mut encoder, &view, clear);
    let drawn = renderer.damage_drawn();
    readback.copy_from(&mut encoder, &texture);
    renderer.submit(&gpu.queue, encoder);
    (readback.read(&gpu.device), drawn)
}

fn runtime(scene: Scene) -> Runtime<Scene> {
    let mut rt = Runtime::new(scene, view, (SIZE.0 as f32, SIZE.1 as f32), Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

/// The same scene drawn whole, by a renderer of its own.
fn fresh(gpu: &Gpu, scene: Scene) -> Vec<u8> {
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    frame(gpu, &mut renderer, &mut runtime(scene), None).0
}

/// A runtime and renderer whose kept frame holds the first scene, drawn whole.
fn kept(gpu: &Gpu) -> (Runtime<Scene>, Renderer) {
    let mut rt = runtime(FIRST);
    let mut renderer = Renderer::new(&gpu.device, OFFSCREEN_FORMAT);
    let (_, drawn) = frame(gpu, &mut renderer, &mut rt, Some(&[[0, 0, SIZE.0, SIZE.1]]));
    assert_eq!(drawn, Err("effect"), "the whole window reaches the bar: the first frame draws whole");
    let (_, drawn) = frame(gpu, &mut renderer, &mut rt, Some(&[SWATCH]));
    assert_eq!(drawn, Ok(KeptDraw::Whole), "then into the kept frame, which is behind");
    (rt, renderer)
}

fn change(rt: &mut Runtime<Scene>, f: impl Fn(&mut Scene)) -> Scene {
    rt.update(|s, tx| { f(s); tx.instant(); });
    rt.frame(0.0);
    rt.state
}

#[test]
fn a_change_away_from_a_backdrop_blur_redraws_only_itself() {
    let Some(gpu) = Gpu::test_headless() else { return };
    let (mut rt, mut renderer) = kept(&gpu);
    let scene = change(&mut rt, |s| s.hue = 200.0);
    let (picture, drawn) = frame(&gpu, &mut renderer, &mut rt, Some(&[SWATCH]));
    assert_eq!(drawn, Ok(KeptDraw::Partial), "the bar reads and paints nothing in the swatch's rectangle");
    assert!(picture == fresh(&gpu, scene), "the partial frame is the whole frame's picture");
}

#[test]
fn a_change_drawn_after_a_blur_within_its_reach_redraws_only_itself() {
    let Some(gpu) = Gpu::test_headless() else { return };
    let (mut rt, mut renderer) = kept(&gpu);
    // A caret below a frosted toolbar: drawn after the bar, so the bar doesn't read it.
    let scene = change(&mut rt, |s| s.after = 250.0);
    let (picture, drawn) = frame(&gpu, &mut renderer, &mut rt, Some(&[NEAR]));
    assert_eq!(drawn, Ok(KeptDraw::Partial));
    assert!(picture == fresh(&gpu, scene));
}

#[test]
fn a_change_the_blur_reads_draws_the_frame_whole() {
    let Some(gpu) = Gpu::test_headless() else { return };
    let (mut rt, mut renderer) = kept(&gpu);
    // Drawn before the bar, outside its rect but within its reach: the bar reads it.
    let scene = change(&mut rt, |s| s.before = 250.0);
    let (picture, drawn) = frame(&gpu, &mut renderer, &mut rt, Some(&[NEAR]));
    assert_eq!(drawn, Err("effect"));
    assert!(picture == fresh(&gpu, scene), "the bar blurs the new dot");

    // Under the bar's rect, once the kept frame is current again.
    let (_, drawn) = frame(&gpu, &mut renderer, &mut rt, Some(&[SWATCH]));
    assert_eq!(drawn, Ok(KeptDraw::Whole), "the kept frame was behind after a whole frame");
    let scene = change(&mut rt, |s| s.under = 300.0);
    let (picture, drawn) = frame(&gpu, &mut renderer, &mut rt, Some(&[[100, 0, 20, 60]]));
    assert_eq!(drawn, Err("effect"));
    assert!(picture == fresh(&gpu, scene), "the bar blurs the new stripe");
}

#[test]
fn touches_counts_any_shared_pixel_and_not_a_shared_edge() {
    let region = [10.0, 10.0, 50.5, 30.0];
    assert!(touches(region, [50, 20, 4, 4]), "a fractional edge reaches into the next pixel");
    assert!(!touches(region, [51, 20, 4, 4]));
    assert!(!touches(region, [0, 0, 10, 10]), "sharing only a corner reaches no pixel");
    assert!(touches(region, [0, 0, 11, 11]));
    assert!(!touches(region, [20, 30, 10, 10]));
}
