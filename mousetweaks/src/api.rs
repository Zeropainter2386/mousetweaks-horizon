//! The 11-22 port's edge: Mouse Tweaks driven through the mod API alone (no game internals, no
//! mixins), so the launcher builds it without the horizon-mixins tool.
//!
//! The screen hooks hand the mod a read-only host, so each mouse event is decided there (whether
//! the screen still gets it) and queued; `render_frame_pre`, the next frame, has a host that can
//! click and runs the tweaks on the queue. Every action is still an ordinary slot click
//! (`MenuRef::click`, predicted by the client and sent as `ContainerClick`), read back before the
//! next one decides.
use crate::{self as mt, Menu, Settings, Tweaks};
use mod_api::{
    ClientHost, Flow, Hooks, Identifier, ItemKey, ItemStack, MenuClick, MenuRef, MenuSlotKind, MouseButton,
    Registrar, RegistrationContext, RenderFramePreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenView, SettingSpec,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};

#[derive(Default)]
struct Mod;

// ---- state -------------------------------------------------------------------------------------

/// A mouse event over a container screen, waiting for a host that can click.
enum Event {
    /// A press the screen had (`hand_empty`: before it).
    Press { hovered: Option<usize>, right: bool, hand_empty: bool },
    /// A right press the port took from the screen: the RMB tweak's start.
    RmbPress { hovered: Option<usize> },
    Drag { hovered: Option<usize>, shift: bool },
    Release { right: bool },
    Scroll { hovered: Option<usize>, delta: f64 },
}

struct State {
    tweaks: Tweaks,
    queue: Vec<(String, Event)>,
    /// A right press was taken from the screen: its release is taken too.
    took_right: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    tweaks: Tweaks::new(),
    queue: Vec::new(),
    took_right: false,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- settings: the game's Options > Mods page --------------------------------------------------

const ORDERS: [&str; 2] = ["first_to_last", "last_to_first"];
const DIRECTIONS: [&str; 4] = ["normal", "inverted", "position_aware", "position_aware_inverted"];
const SCALINGS: [&str; 2] = ["proportional", "always_one"];

fn specs() -> Vec<SettingSpec> {
    let l = |k: &str| format!("mousetweaks.setting.{k}");
    let o = |k: &str, v: &[&str]| v.iter().map(|x| format!("mousetweaks.{k}.{x}")).collect::<Vec<_>>();
    vec![
        SettingSpec::toggle("rmb_tweak", l("rmb_tweak"), true),
        SettingSpec::toggle("lmb_tweak_with_item", l("lmb_tweak_with_item"), true),
        SettingSpec::toggle("lmb_tweak_without_item", l("lmb_tweak_without_item"), true),
        SettingSpec::toggle("wheel_tweak", l("wheel_tweak"), true),
        SettingSpec::choice("wheel_search_order", l("wheel_search_order"), o("order", &ORDERS), 1),
        SettingSpec::choice("wheel_scroll_direction", l("wheel_scroll_direction"), o("direction", &DIRECTIONS), 0),
        SettingSpec::choice("scroll_item_scaling", l("scroll_item_scaling"), o("scaling", &SCALINGS), 0),
        SettingSpec::toggle("debug_log", l("debug_log"), false),
    ]
}

/// The settings, read typed (`setting_bool` / `setting_choice`) and handed to `Settings::read` in
/// the original's text form. Also switches the debug log on or off.
fn settings(host: &dyn ClientHost) -> Settings {
    DEBUG.store(host.setting_bool("debug_log").unwrap_or(false), Ordering::Relaxed);
    Settings::read(|key| {
        let pick = |list: &[&str]| {
            let i = host.setting_choice(key)? as usize;
            list.get(i).map(|s| (*s).to_owned())
        };
        match key {
            "wheel_search_order" => pick(&ORDERS),
            "wheel_scroll_direction" => pick(&DIRECTIONS),
            "scroll_item_scaling" => pick(&SCALINGS),
            _ => host.setting_bool(key).map(|b| b.to_string()),
        }
    })
}

// ---- debug log (Options > Mods > Mouse Tweaks > Debug Log) -------------------------------------

static DEBUG: AtomicBool = AtomicBool::new(false);

/// One line in `%TEMP%\mousetweaks-debug.log` while the Debug Log setting is on.
fn dlog(line: impl FnOnce() -> String) {
    if !DEBUG.load(Ordering::Relaxed) {
        return;
    }
    use std::io::Write;
    let path = std::env::temp_dir().join("mousetweaks-debug.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let _ = writeln!(f, "{t} {}", line());
    }
}

// ---- the open menu -----------------------------------------------------------------------------

/// The screens whose own `mouseScrolled` takes every wheel event (their lists scroll).
fn wheel_taken(menu: Option<&str>) -> bool {
    matches!(menu, Some("minecraft:merchant" | "minecraft:stonecutter" | "minecraft:loom"))
}

/// The container screen the tweaks run in, named so another one starts afresh. Not the creative
/// screen (the API refuses clicks there), a lectern, or a screen with no slots.
fn screen_key(screen: &ScreenView<'_>) -> Option<String> {
    if screen.id != "inventory" || screen.slots == 0 || screen.menu == Some("minecraft:lectern") {
        return None;
    }
    Some(format!("{} {} {}", screen.id, screen.menu.unwrap_or("inventory"), screen.slots))
}

fn menu(host: &dyn ClientHost) -> Option<MenuRef> {
    host.local_player()?.container_menu(host)
}

/// The menu slot under the pointer, from the screen's own slot boxes.
fn hovered(host: &dyn ClientHost, menu: MenuRef, mouse: [f32; 2]) -> Option<usize> {
    let boxes = menu.slot_boxes(host)?;
    boxes.iter().position(|b| {
        b.is_some_and(|[x, y, w, h]| mouse[0] >= x && mouse[0] < x + w && mouse[1] >= y && mouse[1] < y + h)
    })
}

const COLOURS: [&str; 16] = [
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan",
    "purple", "blue", "brown", "green", "red", "black",
];

/// A bundle or a dyed one: it takes items in rather than being placed one by one.
fn is_bundle(host: &dyn ClientHost, item: ItemKey) -> bool {
    let key = |id: &str| Identifier::parse(id).ok().and_then(|i| host.item_key(&i));
    key("minecraft:bundle") == Some(item)
        || COLOURS.iter().any(|c| key(&format!("minecraft:{c}_bundle")) == Some(item))
}

fn shift_down(host: &dyn ClientHost) -> bool {
    host.is_key_down("key.keyboard.left.shift") || host.is_key_down("key.keyboard.right.shift")
}

/// The host a view reads through: a screen hook's (read only) or a frame's (it can click).
enum HostRef<'h> {
    Shared(&'h dyn ClientHost),
    Mut(&'h mut dyn ClientHost),
}

impl HostRef<'_> {
    fn get(&self) -> &dyn ClientHost {
        match self {
            HostRef::Shared(h) => *h,
            HostRef::Mut(h) => &**h,
        }
    }
}

/// The open menu as `Menu`, slots in menu order (`Slot.index`).
struct View<'h> {
    host: HostRef<'h>,
    menu: MenuRef,
    len: usize,
    kinds: Vec<MenuSlotKind>,
    boxes: Vec<Option<[f32; 4]>>,
    /// One stack of each kind seen, by `Stack::kind`.
    protos: Vec<ItemStack>,
}

impl<'h> View<'h> {
    fn new(host: HostRef<'h>, menu: MenuRef) -> Option<Self> {
        let h = host.get();
        let len = menu.slot_count(h)?;
        let kinds = menu.slot_kinds(h).unwrap_or_default();
        let boxes = menu.slot_boxes(h).unwrap_or_default();
        Some(View { host, menu, len, kinds, boxes, protos: Vec::new() })
    }

    fn stack_of(&mut self, stack: Option<ItemStack>) -> Option<mt::Stack> {
        let stack = stack?;
        let kind = match self.protos.iter().position(|p| p.same_item(&stack) && p.same_components(&stack)) {
            Some(k) => k,
            None => {
                self.protos.push(stack.clone());
                self.protos.len() - 1
            }
        };
        Some(mt::Stack {
            kind: kind as u32,
            count: stack.count(),
            max: self.host.get().max_stack_size(stack.item()).unwrap_or(64).clamp(1, 99),
            bundle: is_bundle(self.host.get(), stack.item()),
        })
    }

    fn kind(&self, slot: usize) -> MenuSlotKind {
        self.kinds.get(slot).copied().unwrap_or_default()
    }
}

impl Menu for View<'_> {
    fn len(&self) -> usize {
        self.len
    }
    fn stack(&mut self, slot: usize) -> Option<mt::Stack> {
        let found = self.menu.slot(self.host.get(), slot).flatten();
        self.stack_of(found)
    }
    fn carried(&mut self) -> Option<mt::Stack> {
        let found = self.menu.carried(self.host.get()).flatten();
        self.stack_of(found)
    }
    fn player(&self, slot: usize) -> bool {
        matches!(self.kind(slot), MenuSlotKind::Player(_))
    }
    fn output(&self, slot: usize) -> bool {
        matches!(self.kind(slot), MenuSlotKind::Result)
    }
    fn y(&self, slot: usize) -> f32 {
        self.boxes.get(slot).copied().flatten().map_or(0.0, |b| b[1])
    }
    /// `Slot.mayPlace`: the API tells a client no slot rules, so a result takes nothing, armour
    /// and off hand slots and a container's equipment only what the click would decide (left to
    /// the client's own prediction), and everything else anything.
    fn may_place(&mut self, slot: usize, _stack: mt::Stack) -> bool {
        match self.kind(slot) {
            MenuSlotKind::Result => false,
            MenuSlotKind::Player(i) => i < 36,
            MenuSlotKind::Equipment => false,
            _ => true,
        }
    }
    /// `Slot.getMaxStackSize(stack)`: the item's stack size where the slot takes it.
    fn max_size(&mut self, slot: usize, stack: mt::Stack) -> u32 {
        if self.may_place(slot, stack) { stack.max } else { 0 }
    }
    fn click(&mut self, slot: usize, right: bool, shift: bool) {
        let click = if shift {
            MenuClick::QuickMove { slot }
        } else {
            MenuClick::Pickup { slot: Some(slot), button: if right { MouseButton::Right } else { MouseButton::Left } }
        };
        if let HostRef::Mut(host) = &mut self.host {
            let ok = self.menu.click(&mut **host, &[click]);
            dlog(|| format!("    click slot {slot} right={right} shift={shift} -> {ok:?}"));
        } else {
            dlog(|| format!("    click slot {slot} dropped: read-only host"));
        }
    }
    /// The screen never had the right press (the port takes it), so it has no drag to stop.
    fn stop_rmb_drag(&mut self) {}
}

/// Runs `run` on the open menu with clicks that go to the game at once (each click is read back
/// before the next decides, as in the original).
fn with_menu(host: &mut dyn ClientHost, run: impl FnOnce(&mut View<'_>)) -> Option<()> {
    let menu = menu(&*host)?;
    let mut view = View::new(HostRef::Mut(host), menu)?;
    run(&mut view);
    Some(())
}

// ---- the hooks ---------------------------------------------------------------------------------

fn queue(screen: &ScreenView<'_>, event: Event) {
    if let Some(key) = screen_key(screen) {
        state().queue.push((key, event));
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// The settings on Options > Mods > Mouse Tweaks.
    fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext) {
        let _ = cx;
        for spec in specs() {
            let _ = r.register_setting(spec);
        }
    }

    /// A press over a container screen: the right press that would put an item in a slot is the
    /// RMB tweak's (taken from the screen), any other press goes on and is noted.
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if event.button > 1 || !host.on(mt::ID) || screen_key(&event.screen).is_none() {
            return Flow::Continue;
        }
        let Some(menu) = menu(host) else {
            return Flow::Continue;
        };
        let right = event.button == 1;
        let slot = hovered(host, menu, event.screen.mouse);
        let s = settings(host);
        let Some(mut view) = View::new(HostRef::Shared(host), menu) else {
            return Flow::Continue;
        };
        let hand_empty = view.carried().is_none();
        let take = right && s.rmb && event.modifiers & 1 == 0 && slot.is_some_and(|i| Tweaks::rmb_takes(&mut view, i));
        state().took_right = take;
        if take {
            queue(&event.screen, Event::RmbPress { hovered: slot });
            return Flow::Cancel;
        }
        queue(&event.screen, Event::Press { hovered: slot, right, hand_empty });
        Flow::Continue
    }

    /// The pointer moved with a button held: the drag tweaks, the next frame.
    fn screen_mouse_dragged_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        if !host.on(mt::ID) || screen_key(&event.screen).is_none() {
            return Flow::Continue;
        }
        let Some(menu) = menu(host) else {
            return Flow::Continue;
        };
        let slot = hovered(host, menu, event.screen.mouse);
        queue(&event.screen, Event::Drag { hovered: slot, shift: shift_down(host) });
        Flow::Continue
    }

    /// A button let go: a right release whose press the port took is the port's too.
    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if event.button > 1 || !host.on(mt::ID) {
            return Flow::Continue;
        }
        let right = event.button == 1;
        let took = right && std::mem::take(&mut state().took_right);
        queue(&event.screen, Event::Release { right });
        if took { Flow::Cancel } else { Flow::Continue }
    }

    /// The wheel over a slot is the wheel tweak's (taken even when nothing moves, as the
    /// original); the merchant, stonecutter and loom lists keep theirs.
    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        let s = settings(host);
        let sc = &event.screen;
        dlog(|| {
            format!(
                "wheel {:?} screen={} menu={:?} slots={} mouse={:?} on={} wheel_setting={}",
                event.scroll, sc.id, sc.menu, sc.slots, sc.mouse, host.on(mt::ID), s.wheel
            )
        });
        if !host.on(mt::ID) || screen_key(sc).is_none() || wheel_taken(sc.menu) || !s.wheel {
            dlog(|| "  not ours (mod off, screen, merchant list or setting)".into());
            return Flow::Continue;
        }
        let Some(menu) = menu(host) else {
            dlog(|| "  no container_menu".into());
            return Flow::Continue;
        };
        let Some(slot) = hovered(host, menu, sc.mouse) else {
            dlog(|| format!("  no slot under the pointer (boxes: {})", menu.slot_boxes(host).map_or(-1, |b| b.len() as i64)));
            return Flow::Continue;
        };
        dlog(|| format!("  slot {slot}: queued, wheel taken from the screen"));
        queue(sc, Event::Scroll { hovered: Some(slot), delta: event.scroll[1] });
        Flow::Cancel
    }

    /// Each frame: the queued events, in order, with a host that can click.
    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        let _ = event;
        let mut st = state();
        if st.queue.is_empty() {
            return;
        }
        let events = std::mem::take(&mut st.queue);
        let s = settings(&*host);
        for (key, e) in events {
            let t = &mut st.tweaks;
            if !t.update_screen(Some(&key)) {
                continue;
            }
            match e {
                Event::Press { hovered, right, hand_empty } => t.press_at(hovered, right, hand_empty),
                Event::RmbPress { hovered } => {
                    let _ = with_menu(host, |m| t.rmb_start(m, hovered, &s));
                }
                Event::Drag { hovered, shift } => {
                    if t.dragging() {
                        let _ = with_menu(host, |m| t.drag(m, hovered, shift, &s));
                    }
                }
                Event::Release { right } => t.release(right),
                Event::Scroll { hovered, delta } => {
                    dlog(|| format!("frame: wheel {delta} over {hovered:?}, settings {s:?}"));
                    let ran = with_menu(host, |m| {
                        if DEBUG.load(Ordering::Relaxed) {
                            let here = hovered.and_then(|h| m.stack(h));
                            let mouse = m.carried();
                            let kinds = hovered.map(|h| m.kind(h));
                            let mine = hovered.map_or(0, |h| (0..m.len()).filter(|&i| m.player(i) == m.player(h)).count());
                            dlog(|| format!("  len={} kind={kinds:?} here={here:?} carried={mouse:?} same_side={mine}", m.len()));
                        }
                        let taken = t.scroll(m, hovered, delta, &s);
                        dlog(|| format!("  scroll returned {taken}"));
                    });
                    if ran.is_none() {
                        dlog(|| "  no menu view this frame".into());
                    }
                }
            }
        }
    }
}
