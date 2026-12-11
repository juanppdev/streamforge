use crate::state::{
    StudioState,
    source::{Source, SourceKind, SourceTransform},
};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use streamforge_core::CanvasOrientation;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Move,
    Resize(i32, i32),
    Crop(i32, i32),
    Rotate,
}
#[derive(Clone)]
struct Gesture {
    scene: u64,
    source: u64,
    vertical: bool,
    start: Pos2,
    original: SourceTransform,
    mode: Mode,
    preview: SourceTransform,
    crop_before: [f32; 4],
    crop_preview: [f32; 4],
}
#[derive(Clone)]
struct Change {
    scene: u64,
    source: u64,
    vertical: bool,
    before: SourceTransform,
    after: SourceTransform,
    crop: Option<([f32; 4], [f32; 4])>,
}
#[derive(Clone, Default)]
struct Editor {
    gesture: Option<Gesture>,
    drag_gate: DragGate,
    undo: Vec<Change>,
    redo: Vec<Change>,
    clipboard: Option<Source>,
    vertical: bool,
}
// A cancelled gesture cannot be restarted by a stale egui drag response.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum DragGate {
    #[default]
    Idle,
    Armed(bool),
    Blocked,
}
impl DragGate {
    fn cancel(&mut self) {
        *self = Self::Blocked;
    }
    fn observe(&mut self, focused: bool, down: bool, pressed: bool, canvas: bool, inside: bool) {
        if !focused {
            self.cancel();
        } else if *self == Self::Blocked {
            if !down && !pressed {
                *self = Self::Idle;
            }
        } else if pressed && down && inside {
            *self = Self::Armed(canvas);
        } else if !down {
            *self = Self::Idle;
        }
    }
    fn take(&mut self, canvas: bool) -> bool {
        if *self == Self::Armed(canvas) {
            *self = Self::Idle;
            true
        } else {
            false
        }
    }
}

// Windows input state is independent of egui's cached focus and pointer state.
#[cfg(windows)]
fn native_drag_state() -> (bool, bool) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut std::ffi::c_void;
        fn GetWindowThreadProcessId(window: *mut std::ffi::c_void, pid: *mut u32) -> u32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetSystemMetrics(index: i32) -> i32;
    }
    // SAFETY: these Win32 calls take no borrowed handles or retained pointers.
    unsafe {
        let window = GetForegroundWindow();
        let mut pid = 0;
        let foreground = !window.is_null()
            && GetWindowThreadProcessId(window, &mut pid) != 0
            && pid == std::process::id();
        // SM_SWAPBUTTON = 23; VK_LBUTTON = 1; VK_RBUTTON = 2.
        let primary = if GetSystemMetrics(23) != 0 { 2 } else { 1 };
        (foreground, GetAsyncKeyState(primary) < 0)
    }
}

fn key() -> egui::Id {
    egui::Id::new("scene_editor_b6")
}
fn transform(s: &Source, v: bool) -> SourceTransform {
    if v {
        s.vertical_transform
    } else {
        s.horizontal_transform
    }
}
fn assign(s: &mut Source, v: bool, t: SourceTransform) {
    if v {
        s.vertical_transform = t;
    } else {
        s.horizontal_transform = t;
    }
}
fn rotate(p: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.to_radians().sin_cos();
    egui::vec2(c * p.x - s * p.y, s * p.x + c * p.y)
}
fn center(r: Rect, t: SourceTransform) -> Pos2 {
    r.min
        + egui::vec2(
            (t.x + t.width / 2.) * r.width(),
            (t.y + t.height / 2.) * r.height(),
        )
}
fn point(r: Rect, t: SourceTransform, x: f32, y: f32) -> Pos2 {
    center(r, t)
        + rotate(
            egui::vec2(x * t.width * r.width() / 2., y * t.height * r.height() / 2.),
            t.rotation,
        )
}
fn hit(r: Rect, t: SourceTransform, p: Pos2) -> bool {
    let d = rotate(p - center(r, t), -t.rotation);
    d.x.abs() <= t.width * r.width() / 2. && d.y.abs() <= t.height * r.height() / 2.
}
fn eligible(s: &Source, v: bool) -> bool {
    s.visible
        && (if v {
            s.vertical_enabled
        } else {
            s.horizontal_enabled
        })
        && matches!(s.kind, SourceKind::Color | SourceKind::Image)
        && (s.kind != SourceKind::Image || !s.visual.image_path.is_empty())
}
const HANDLES: [(i32, i32); 8] = [
    (-1, -1),
    (0, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (0, 1),
    (1, 1),
];
fn rotation_handle(r: Rect, t: SourceTransform) -> Pos2 {
    point(r, t, 0., -1.) + rotate(egui::vec2(0., -22.), t.rotation)
}
fn crop_drag(g: &Gesture, r: Rect, p: Pos2, x: i32, y: i32) -> [f32; 4] {
    let d = rotate(p - g.start, -g.original.rotation);
    let [u, v, w, h] = g.crop_before;
    let dx = d.x / (g.original.width * r.width()).max(1.) * w;
    let dy = d.y / (g.original.height * r.height()).max(1.) * h;
    let (mut l, mut top, mut right, mut bottom) = (u, v, u + w, v + h);
    let eps = 0.001_f32.min(w).min(h);
    if x < 0 {
        l = (u + dx).clamp(0., right - eps);
    } else if x > 0 {
        right = (right + dx).clamp(l + eps, 1.);
    }
    if y < 0 {
        top = (v + dy).clamp(0., bottom - eps);
    } else if y > 0 {
        bottom = (bottom + dy).clamp(top + eps, 1.);
    }
    [l, top, right - l, bottom - top]
}
fn calculate(g: &Gesture, r: Rect, p: Pos2, shift: bool, snap: bool) -> SourceTransform {
    let mut t = g.original;
    let d = p - g.start;
    match g.mode {
        Mode::Move => {
            t.x += d.x / r.width();
            t.y += d.y / r.height();
            if snap && t.rotation.abs() < 0.001 {
                for (value, size, pixels) in [
                    (&mut t.x, t.width, r.width()),
                    (&mut t.y, t.height, r.height()),
                ] {
                    for target in [0., (1. - size) / 2., 1. - size] {
                        if (*value - target).abs() * pixels < 7. {
                            *value = target;
                            break;
                        }
                    }
                }
            }
        }
        Mode::Crop(_, _) => {}
        Mode::Rotate => {
            let c = center(r, t);
            let a = g.start - c;
            let b = p - c;
            t.rotation =
                (t.rotation + (b.y.atan2(b.x) - a.y.atan2(a.x)).to_degrees()).rem_euclid(360.);
            if shift {
                t.rotation = (t.rotation / 15.).round() * 15.;
            }
        }
        Mode::Resize(x, y) => {
            let local = rotate(d, -t.rotation);
            let w = t.width * r.width();
            let h = t.height * r.height();
            let mut nw = (w + local.x * x as f32).clamp(r.width() * 0.01, r.width() * 4.);
            let mut nh = (h + local.y * y as f32).clamp(r.height() * 0.01, r.height() * 4.);
            if shift {
                let scale = if x == 0 {
                    nh / h
                } else if y == 0 {
                    nw / w
                } else if (nw / w - 1.).abs() > (nh / h - 1.).abs() {
                    nw / w
                } else {
                    nh / h
                };
                let scale = scale.clamp(
                    (r.width() * 0.01 / w).max(r.height() * 0.01 / h),
                    (r.width() * 4. / w).min(r.height() * 4. / h),
                );
                nw = w * scale;
                nh = h * scale;
            }
            let c = center(r, t)
                + rotate(
                    egui::vec2((nw - w) * x as f32 / 2., (nh - h) * y as f32 / 2.),
                    t.rotation,
                );
            t.width = nw / r.width();
            t.height = nh / r.height();
            t.x = (c.x - r.left() - nw / 2.) / r.width();
            t.y = (c.y - r.top() - nh / 2.) / r.height();
        }
    }
    t
}
pub fn clear(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Editor>(key()));
}
pub fn draft(ctx: &egui::Context, state: &StudioState) -> Option<Source> {
    let e = ctx.data(|d| d.get_temp::<Editor>(key()))?;
    let g = e.gesture?;
    if state.selected_scene != Some(g.scene) || state.selected_source != Some(g.source) {
        return None;
    }
    let mut s = state
        .active_scene()?
        .sources
        .iter()
        .find(|s| s.id == g.source && !s.locked && eligible(s, g.vertical))?
        .clone();
    assign(&mut s, g.vertical, g.preview);
    s.set_crop(g.vertical, g.crop_preview);
    Some(s)
}
fn apply(state: &mut StudioState, c: &Change, undo: bool) -> bool {
    if let Some(s) = state
        .scenes
        .iter_mut()
        .find(|s| s.id == c.scene)
        .and_then(|s| s.sources.iter_mut().find(|s| s.id == c.source && !s.locked))
    {
        if let Some((before, after)) = c.crop {
            if s.crop(c.vertical) != if undo { after } else { before } {
                return false;
            }
            s.set_crop(c.vertical, if undo { before } else { after });
            return true;
        }
        let expected = if undo { c.after } else { c.before };
        if transform(s, c.vertical) != expected {
            return false;
        }
        assign(s, c.vertical, if undo { c.before } else { c.after });
        true
    } else {
        false
    }
}
fn history_step(e: &mut Editor, state: &mut StudioState, undo: bool) -> bool {
    let entry = if undo { e.undo.last() } else { e.redo.last() }.cloned();
    let Some(c) = entry else {
        return false;
    };
    if !apply(state, &c, undo) {
        state.notification = Some(
            "History blocked: source missing, locked or transform changed outside the editor."
                .into(),
        );
        return false;
    }
    if undo {
        e.undo.pop();
        e.redo.push(c);
    } else {
        e.redo.pop();
        e.undo.push(c);
    }
    true
}
fn selected(state: &StudioState) -> Option<Source> {
    state
        .active_scene()?
        .sources
        .iter()
        .find(|s| Some(s.id) == state.selected_source)
        .cloned()
}
fn paste(state: &mut StudioState, mut source: Source) {
    if state.active_scene().is_none() {
        return;
    }
    state.add_source(source.kind);
    if let Some(id) = state.selected_source {
        source.id = id;
        source.name = format!("{} Copy", source.name);
        source.locked = false;
        if let Some(dst) = state
            .active_scene_mut()
            .and_then(|sc| sc.sources.iter_mut().find(|s| s.id == id))
        {
            *dst = source;
        }
    }
}
fn record(e: &mut Editor, state: &mut StudioState, after: SourceTransform) {
    if let (Some(scene), Some(s)) = (state.selected_scene, selected(state)) {
        let c = Change {
            scene,
            source: s.id,
            vertical: e.vertical,
            before: transform(&s, e.vertical),
            after,
            crop: None,
        };
        if c.before != c.after && apply(state, &c, false) {
            e.undo.push(c);
            if e.undo.len() > 100 {
                e.undo.remove(0);
            }
            e.redo.clear();
        }
    }
}
fn duplicate_scene(state: &mut StudioState) {
    if let Some(sc) = state.active_scene().cloned() {
        state.add_scene(format!("{} Copy", sc.name));
        for source in sc.sources.into_iter().rev() {
            let name = source.name.clone();
            let locked = source.locked;
            paste(state, source);
            if let Some(id) = state.selected_source {
                if let Some(dst) = state
                    .active_scene_mut()
                    .and_then(|sc| sc.sources.iter_mut().find(|s| s.id == id))
                {
                    dst.name = name;
                    dst.locked = locked;
                }
            }
        }
    }
}
fn actions(ui: &mut Ui, e: &mut Editor, state: &mut StudioState) {
    let source = selected(state);
    let editable = source.as_ref().is_some_and(|s| !s.locked);
    if ui
        .add_enabled(source.is_some(), egui::Button::new("Copy source"))
        .clicked()
    {
        e.clipboard = source.clone();
        ui.close();
    }
    if ui
        .add_enabled(
            e.clipboard.is_some() && state.active_scene().is_some(),
            egui::Button::new("Paste source"),
        )
        .clicked()
    {
        if let Some(s) = e.clipboard.clone() {
            paste(state, s);
        }
        ui.close();
    }
    if ui
        .add_enabled(source.is_some(), egui::Button::new("Duplicate source"))
        .clicked()
    {
        if let Some(s) = source.clone() {
            paste(state, s);
        }
        ui.close();
    }
    if ui
        .add_enabled(
            state.active_scene().is_some(),
            egui::Button::new("Duplicate scene"),
        )
        .clicked()
    {
        duplicate_scene(state);
        ui.close();
    }
    if ui
        .add_enabled(editable, egui::Button::new("Reset transform"))
        .clicked()
    {
        record(e, state, SourceTransform::default());
        ui.close();
    }
    if ui
        .add_enabled(
            editable,
            egui::Button::new("Copy other canvas transform here"),
        )
        .clicked()
    {
        if let Some(s) = source.as_ref() {
            record(e, state, transform(s, !e.vertical));
        }
        ui.close();
    }
}
fn keyboard(ui: &Ui, e: &mut Editor, state: &mut StudioState) {
    if ui.ctx().wants_keyboard_input() {
        return;
    }
    let (undo, redo, delta, shift) = ui.input(|i| {
        let m = i.modifiers;
        let key = |k| i.key_pressed(k);
        (
            m.command && !m.shift && key(egui::Key::Z),
            m.command && (key(egui::Key::Y) || (m.shift && key(egui::Key::Z))),
            egui::vec2(
                (key(egui::Key::ArrowRight) as i32 - key(egui::Key::ArrowLeft) as i32) as f32,
                (key(egui::Key::ArrowDown) as i32 - key(egui::Key::ArrowUp) as i32) as f32,
            ),
            m.shift,
        )
    });
    let (copy, paste_key, duplicate, reset) = ui.input(|i| {
        (
            (i.modifiers.command && i.key_pressed(egui::Key::C))
                || i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
            (i.modifiers.command && i.key_pressed(egui::Key::V))
                || i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))),
            i.modifiers.command && i.key_pressed(egui::Key::D),
            i.modifiers.command && i.key_pressed(egui::Key::R),
        )
    });
    if copy {
        if let Some(s) = selected(state) {
            e.clipboard = Some(s);
            state.notification = Some("Source copied".into());
        }
    } else if paste_key {
        if let Some(s) = e.clipboard.clone() {
            paste(state, s);
        }
    } else if duplicate {
        if let Some(s) = selected(state) {
            paste(state, s);
        }
    } else if reset {
        record(e, state, SourceTransform::default());
    } else if undo {
        history_step(e, state, true);
    } else if redo {
        history_step(e, state, false);
    } else if delta != Vec2::ZERO {
        if let Some(s) = selected(state).filter(|s| !s.locked) {
            let mut t = transform(&s, e.vertical);
            let (w, h) = if e.vertical {
                (state.video.vertical_width, state.video.vertical_height)
            } else {
                (state.video.horizontal_width, state.video.horizontal_height)
            };
            let step = if shift { 10. } else { 1. };
            t.x += delta.x * step / w.max(1) as f32;
            t.y += delta.y * step / h.max(1) as f32;
            record(e, state, t);
        }
    }
}
pub fn toolbar(ui: &mut Ui, state: &mut StudioState) {
    let mut e = ui
        .ctx()
        .data(|d| d.get_temp::<Editor>(key()))
        .unwrap_or_default();
    let busy = e.gesture.is_some() || crate::panels::sources::live_draft(ui.ctx(), state).is_some();
    if !busy {
        keyboard(ui, &mut e, state);
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut e.vertical,false,"Horizontal");
        ui.selectable_value(&mut e.vertical,true,"Vertical");
        ui.add_enabled_ui(!busy,|ui|{ui.menu_button("Source actions",|ui|actions(ui,&mut e,state));});
        if ui.add_enabled(!busy && !e.undo.is_empty(), egui::Button::new(format!("Undo transform ({})", e.undo.len()))).clicked() {
            history_step(&mut e, state, true);
            ui.ctx().request_repaint();
        }
        if ui.add_enabled(!busy && !e.redo.is_empty(), egui::Button::new(format!("Redo transform ({})", e.redo.len()))).clicked() {
            history_step(&mut e, state, false);
            ui.ctx().request_repaint();
        }
        if busy { ui.small("Finish gesture or close Visual properties first"); }
        ui.small("Shift: proportional / angle snap · Alt: disable position snap / crop handles (active canvas) · Esc: cancel");
    });
    ui.ctx().data_mut(|d| d.insert_temp(key(), e));
}
pub fn show(ui: &mut Ui, r: Rect, state: &mut StudioState, orientation: CanvasOrientation) {
    if r.width() < 1. || r.height() < 1. {
        return;
    }
    let v = matches!(orientation, CanvasOrientation::Vertical);
    let ctx = ui.ctx().clone();
    let mut e = ctx
        .data(|d| d.get_temp::<Editor>(key()))
        .unwrap_or_default();
    let Some(scene) = state.active_scene() else {
        return;
    };
    let scene_id = scene.id;
    if e.gesture.as_ref().is_some_and(|g| {
        g.scene != scene_id
            || state.selected_source != Some(g.source)
            || !scene
                .sources
                .iter()
                .any(|s| s.id == g.source && !s.locked && eligible(s, g.vertical))
    }) {
        e.gesture = None;
        e.drag_gate.cancel();
        ctx.request_repaint();
    }
    let response = ui.interact(
        r,
        ui.id().with(("canvas_editor", v)),
        Sense::click_and_drag(),
    );
    let busy = crate::panels::sources::live_draft(&ctx, state).is_some();
    let selected = scene
        .sources
        .iter()
        .find(|s| Some(s.id) == state.selected_source && eligible(s, v));
    let pointer = ctx.input(|i| i.pointer.interact_pos());
    let (pressed, _egui_down, lost_focus, press_inside) = ctx.input(|i| {
        (
            i.pointer.primary_pressed(),
            i.pointer.primary_down(),
            i.events
                .iter()
                .any(|event| matches!(event, egui::Event::WindowFocused(false))),
            i.pointer.press_origin().is_some_and(|p| r.contains(p)),
        )
    });
    #[cfg(windows)]
    let (foreground, physical_down) = native_drag_state();
    #[cfg(not(windows))]
    let (foreground, physical_down) = (!lost_focus, _egui_down);
    let focused = foreground && !lost_focus;
    e.drag_gate.observe(
        focused,
        physical_down,
        pressed && physical_down && e.gesture.is_none(),
        v,
        press_inside && !busy,
    );
    let drag_started = !busy
        && e.gesture.is_none()
        && focused
        && physical_down
        && response.drag_started_by(egui::PointerButton::Primary)
        && e.drag_gate.take(v);
    if !busy && e.gesture.is_none() && focused && (drag_started || response.clicked()) {
        if let Some(p) = pointer {
            let start = if drag_started {
                ctx.input(|i| i.pointer.press_origin()).unwrap_or(p)
            } else {
                p
            };
            let handle = selected.filter(|s| !s.locked).and_then(|s| {
                let t = transform(s, v);
                if rotation_handle(r, t).distance(start) < 9. {
                    Some((s, Mode::Rotate))
                } else {
                    HANDLES
                        .iter()
                        .find(|&&(x, y)| point(r, t, x as f32, y as f32).distance(start) < 8.)
                        .map(|&(x, y)| {
                            (
                                s,
                                if ctx.input(|i| i.modifiers.alt) {
                                    Mode::Crop(x, y)
                                } else {
                                    Mode::Resize(x, y)
                                },
                            )
                        })
                }
            });
            let picked = handle.or_else(|| {
                scene
                    .sources
                    .iter()
                    .find(|s| eligible(s, v) && hit(r, transform(s, v), start))
                    .map(|s| (s, Mode::Move))
            });
            let id = picked.map(|(s, _)| s.id);
            if let Some((s, mode)) = picked {
                if drag_started && !s.locked {
                    let t = transform(s, v);
                    e.gesture = Some(Gesture {
                        scene: scene_id,
                        source: s.id,
                        vertical: v,
                        start,
                        original: t,
                        mode,
                        preview: t,
                        crop_before: s.crop(v),
                        crop_preview: s.crop(v),
                    });
                }
            }
            state.selected_source = id;
            e.vertical = v;
            ctx.request_repaint();
        }
    }
    if !busy && e.gesture.is_none() {
        if response.secondary_clicked() {
            if let Some(p) = pointer {
                state.selected_source = state
                    .active_scene()
                    .and_then(|sc| {
                        sc.sources
                            .iter()
                            .find(|s| eligible(s, v) && hit(r, transform(s, v), p))
                    })
                    .map(|s| s.id);
                e.vertical = v;
            }
        }
        response.context_menu(|ui| {
            actions(ui, &mut e, state);
        });
    }
    let mut commit = None;
    if let Some(g) = e.gesture.as_mut().filter(|g| g.vertical == v) {
        let released = ctx.input(|i| i.pointer.primary_released());
        let cancel = ctx.input(|i| {
            i.key_pressed(egui::Key::Escape)
                || i.events
                    .iter()
                    .any(|event| matches!(event, egui::Event::WindowFocused(false)))
                || (!i.pointer.primary_down() && !released)
        });
        #[cfg(windows)]
        let cancel = {
            let (foreground, primary_down) = native_drag_state();
            cancel || !focused || !foreground || (!primary_down && !released)
        };
        // A lost release must discard the draft, never commit it as a normal drag.
        if cancel {
            e.drag_gate.cancel();
            e.gesture = None;
            ctx.request_repaint();
        } else {
            if let Some(p) = pointer {
                let mut next = calculate(
                    g,
                    r,
                    p,
                    ctx.input(|i| i.modifiers.shift),
                    !ctx.input(|i| i.modifiers.alt),
                );
                if g.mode == Mode::Move
                    && !ctx.input(|i| i.modifiers.alt)
                    && next.rotation.abs() < 0.001
                {
                    if let Some(sc) = state.active_scene() {
                        for other in sc
                            .sources
                            .iter()
                            .filter(|s| s.id != g.source && eligible(s, v))
                        {
                            let t = transform(other, v);
                            if t.rotation.abs() < 0.001 {
                                for (value, size, a, b, pixels) in [
                                    (&mut next.x, next.width, t.x, t.width, r.width()),
                                    (&mut next.y, next.height, t.y, t.height, r.height()),
                                ] {
                                    let mut best = 7.;
                                    let mut target = *value;
                                    for edge in [a, a + b / 2., a + b] {
                                        for offset in [0., size / 2., size] {
                                            let d = (edge - offset - *value).abs() * pixels;
                                            if d < best {
                                                best = d;
                                                target = edge - offset;
                                            }
                                        }
                                    }
                                    *value = target;
                                }
                            }
                        }
                    }
                }
                if let Mode::Crop(x, y) = g.mode {
                    let crop = crop_drag(g, r, p, x, y);
                    if crop != g.crop_preview {
                        g.crop_preview = crop;
                        ctx.request_repaint();
                    }
                }
                if next != g.preview {
                    g.preview = next;
                    ctx.request_repaint();
                }
            }
            if released {
                commit = Some(Change {
                    scene: g.scene,
                    source: g.source,
                    vertical: v,
                    before: g.original,
                    after: g.preview,
                    crop: if matches!(g.mode, Mode::Crop(_, _)) {
                        Some((g.crop_before, g.crop_preview))
                    } else {
                        None
                    },
                });
                e.gesture = None;
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
        }
    }
    if let Some(c) = commit {
        if c.before != c.after || c.crop.is_some_and(|(a, b)| a != b) {
            if apply(state, &c, false) {
                e.undo.push(c);
                if e.undo.len() > 100 {
                    e.undo.remove(0);
                }
                e.redo.clear();
            } else {
                state.notification =
                    Some("Gesture could not be committed: source changed or locked.".into());
            }
        }
    }
    if let Some(s) = state.active_scene().and_then(|sc| {
        sc.sources
            .iter()
            .find(|s| Some(s.id) == state.selected_source && eligible(s, v))
    }) {
        let t = e
            .gesture
            .as_ref()
            .filter(|g| g.source == s.id && g.vertical == v)
            .map(|g| g.preview)
            .unwrap_or_else(|| transform(s, v));
        let painter = ui.painter_at(r);
        let color = if s.locked {
            Color32::GRAY
        } else {
            Color32::from_rgb(170, 145, 255)
        };
        let corners = [
            point(r, t, -1., -1.),
            point(r, t, 1., -1.),
            point(r, t, 1., 1.),
            point(r, t, -1., 1.),
        ];
        for i in 0..4 {
            painter.line_segment([corners[i], corners[(i + 1) % 4]], Stroke::new(1.5, color));
        }
        if !s.locked && !busy {
            for (x, y) in HANDLES {
                painter.rect_filled(
                    Rect::from_center_size(point(r, t, x as f32, y as f32), egui::vec2(7., 7.)),
                    1.,
                    color,
                );
            }
            let h = rotation_handle(r, t);
            painter.line_segment([point(r, t, 0., -1.), h], Stroke::new(1., color));
            painter.circle_filled(h, 4., color);
        }
        if e.gesture
            .as_ref()
            .is_some_and(|g| g.vertical == v && g.mode == Mode::Move)
            && t.rotation.abs() < 0.001
        {
            if !ctx.input(|i| i.modifiers.alt) {
                if let Some(sc) = state.active_scene() {
                    for other in sc.sources.iter().filter(|o| o.id != s.id && eligible(o, v)) {
                        let a = transform(other, v);
                        if a.rotation.abs() < 0.001 {
                            for x in [a.x, a.x + a.width / 2., a.x + a.width] {
                                if [t.x, t.x + t.width / 2., t.x + t.width]
                                    .iter()
                                    .any(|b| (*b - x).abs() * r.width() < 0.5)
                                {
                                    let px = r.left() + x * r.width();
                                    painter.line_segment(
                                        [egui::pos2(px, r.top()), egui::pos2(px, r.bottom())],
                                        Stroke::new(1., Color32::GREEN),
                                    );
                                }
                            }
                            for y in [a.y, a.y + a.height / 2., a.y + a.height] {
                                if [t.y, t.y + t.height / 2., t.y + t.height]
                                    .iter()
                                    .any(|b| (*b - y).abs() * r.height() < 0.5)
                                {
                                    let py = r.top() + y * r.height();
                                    painter.line_segment(
                                        [egui::pos2(r.left(), py), egui::pos2(r.right(), py)],
                                        Stroke::new(1., Color32::GREEN),
                                    );
                                }
                            }
                        }
                    }
                }
            }
            let c = center(r, t);
            if (c.x - r.center().x).abs() < 0.5 {
                painter.line_segment(
                    [egui::pos2(c.x, r.top()), egui::pos2(c.x, r.bottom())],
                    Stroke::new(1., Color32::GREEN),
                );
            }
            if (c.y - r.center().y).abs() < 0.5 {
                painter.line_segment(
                    [egui::pos2(r.left(), c.y), egui::pos2(r.right(), c.y)],
                    Stroke::new(1., Color32::GREEN),
                );
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(key(), e));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotated_hit() {
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(200., 100.));
        let t = SourceTransform {
            x: 0.25,
            y: 0.25,
            width: 0.5,
            height: 0.5,
            rotation: 90.,
            opacity: 1.,
        };
        assert!(hit(r, t, r.center()));
        assert!(!hit(r, t, egui::pos2(150., 50.)));
    }
    #[test]
    fn coordinate_center() {
        let r = Rect::from_min_size(Pos2::ZERO, egui::vec2(200., 100.));
        assert_eq!(center(r, SourceTransform::default()), r.center());
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    #[test]
    fn history_round_trip_and_locked_source() {
        let mut state = StudioState::default();
        state.add_source(SourceKind::Color);
        let scene = state.selected_scene.unwrap();
        let source = state.selected_source.unwrap();
        let before = state
            .active_scene()
            .unwrap()
            .sources
            .iter()
            .find(|s| s.id == source)
            .unwrap()
            .horizontal_transform;
        let mut after = before;
        after.x += 0.125;
        let c = Change {
            scene,
            source,
            vertical: false,
            before,
            after,
            crop: None,
        };
        assert!(apply(&mut state, &c, false));
        let mut e = Editor::default();
        e.undo.push(c);
        assert!(history_step(&mut e, &mut state, true));
        assert_eq!(e.redo.len(), 1);
        assert!(history_step(&mut e, &mut state, false));
        assert_eq!(e.undo.len(), 1);
        state
            .active_scene_mut()
            .unwrap()
            .sources
            .iter_mut()
            .find(|s| s.id == source)
            .unwrap()
            .locked = true;
        assert!(!history_step(&mut e, &mut state, true));
        assert_eq!(e.undo.len(), 1);
    }
}

#[cfg(test)]
mod independent_crop_tests {
    use super::*;
    #[test]
    fn crop_history_is_orientation_specific() {
        let mut state = StudioState::default();
        state.add_source(SourceKind::Image);
        let s = selected(&state).unwrap();
        let before = s.crop(false);
        let after = [0.1, 0.2, 0.7, 0.6];
        let c = Change {
            scene: state.selected_scene.unwrap(),
            source: s.id,
            vertical: false,
            before: s.horizontal_transform,
            after: s.horizontal_transform,
            crop: Some((before, after)),
        };
        assert!(apply(&mut state, &c, false));
        let edited = selected(&state).unwrap();
        assert_eq!(edited.crop(false), after);
        assert_eq!(edited.crop(true), s.crop(true));
        assert!(apply(&mut state, &c, true));
        assert_eq!(selected(&state).unwrap().crop(false), before);
        assert!(apply(&mut state, &c, false));
        assert_eq!(selected(&state).unwrap().crop(true), s.crop(true));
    }
}

#[cfg(test)]
mod drag_gate_tests {
    use super::DragGate;

    #[test]
    fn cancelled_drag_requires_release_and_new_press() {
        let mut gate = DragGate::default();
        gate.observe(true, true, true, false, true);
        assert!(gate.take(false));
        gate.cancel();
        gate.observe(true, true, false, false, true);
        assert!(!gate.take(false));
        gate.observe(true, false, false, false, true);
        assert!(!gate.take(false));
        gate.observe(true, true, true, false, true);
        assert!(gate.take(false));
    }

    #[test]
    fn arm_is_canvas_specific_and_consumed_once() {
        let mut gate = DragGate::default();
        gate.observe(true, true, true, true, true);
        assert!(!gate.take(false));
        assert!(gate.take(true));
        assert!(!gate.take(true));
    }

    #[test]
    fn focus_loss_blocks_pending_press() {
        let mut gate = DragGate::default();
        gate.observe(true, true, true, false, true);
        gate.observe(false, true, false, false, true);
        assert!(!gate.take(false));
        gate.observe(true, true, false, false, true);
        assert!(!gate.take(false));
    }
}
