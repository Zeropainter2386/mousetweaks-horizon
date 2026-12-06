# Mouse Tweaks 1.2.0: the MCRE-Mods port rewritten on the 11-22 mod API

Original: Mouse Tweaks by Ivan Molodetskikh (YaLTeR), BSD-3-Clause. Horizon port 1.1.0: MCRE-Mods
(DeportedToHell), taken from voltzz900/MCRE-Mods `188cf56` (`mousetweaks/`), made for Nightly
`fdc87ae`. LICENSE kept; NOTICE kept and extended.

Package: `out/mousetweaks-1.2.0.hmod` (native, **no `[[native.mixin]]`**, so the 11-22 launcher
builds it without the horizon-mixins tool). Status: type-checks against the 11-22 SDK's `mod_api`
(rustc 1.99.1, the launcher's own, `tools/check-api-mod.sh`), no warnings; the original's 19 unit
tests pass. Confirmed working in game on 11-22 (2026-12-05).

## Why a rewrite and not a port

1.1.0 reached into the game: three support modules in `game.rs`, mixins on `tweak_press`,
`tweak_scroll`, `inventory_drag_move`, `inventory_mouse_release` and `draw_options`, and the old
named hooks. On 11-22 those need the horizon-mixins tool at `e59da90`, which the launcher can no
longer download (horizon-rust's GitHub is 404). 11-22's mod API now has what the tweaks need.

## What changed

| 1.1.0 | 1.2.0 |
|---|---|
| `runtime.rs` (logic, no game types) | `src/lib.rs`, unchanged except two entry points: `press_at` (the press is recorded after the screen had it, so "hand empty before" is passed in) and `rmb_start` / `rmb_takes` (below) |
| `glue.rs` in `game.rs` (`View` over `Game`) | `src/api.rs`: `View` over `MenuRef` — `slot`, `carried`, `slot_count`, `slot_kinds`, `slot_boxes`, `click` (`MenuClick::Pickup` / `QuickMove`), from `local_player().container_menu()` |
| mixins on the container screen's press / drag / release / wheel | hooks `screen_mouse_button_pressed_pre`, `screen_mouse_dragged_pre`, `screen_mouse_button_released_pre`, `screen_mouse_scrolled_pre` |
| hovered slot from `Game::inventory_target` | the slot box under `screen.mouse` |
| `Game::menu_click` | `MenuRef::click`, through the client's own prediction and `ContainerClick` |
| `Slot.mayPlace` / `getMaxStackSize` from the menu engine (`menu_session`, `takes_one`) | not readable on a client through the API: a result slot takes nothing, armour / off hand / container equipment take nothing, anything else takes up to the item's stack size (`max_stack_size`); a click a slot refuses is undone by the client's prediction and read back |
| `stop_rmb_drag` (clears `inv_drag`, skips the release) | the port takes the right press from the screen instead (cancels it) when the RMB tweak would put an item in that slot, puts that first item itself, and takes the matching release; any other right press (empty hand, incompatible or full slot, Shift) stays the screen's own |
| hooks `mods`, `settings`, `settings_click`, `frame`, the own "Mouse Tweaks Options" screen (`screen.rs`, `draw_options` cover, `screen_*` hooks) | the game's Options > Mods page: 7 registered settings (`SettingSpec::toggle` / `choice`), same keys and defaults, labels in `assets/mousetweaks/lang/{en_us,ru_ru}.json`; the own screen is gone |
| `native_on` | `host.on("mousetweaks")` |
| bundle from the item id | `item_key` of `minecraft:bundle` and the 16 dyed ones |

The screen hooks get a read-only host, so clicks can't happen there. Each event is decided in its
hook (taken from the screen or not) and queued; `render_frame_pre` (the next frame, with a host
that can click) runs the original logic on the queue. Clicks therefore come up to one frame after
the mouse event.

## Known differences / to check in game

- Creative inventory: no tweaks (the API refuses clicks on the creative screen). 1.1.0 worked on
  the creative player slots.
- Menus the API's `container_menu` refuses (crafting table, merchant, workstations, lectern,
  mounts) get no tweaks; 1.1.0 worked in crafting tables and furnaces through the menu engine.
- Slot rules are approximated (above): pulling into a furnace's fuel or input slot relies on the
  client's prediction to refuse.
- Turn off Horizon's own Options > Extras > Mouse Tweaks, or both act. (1.1.0 switched it off
  through its mixin; the API can't.)
- Whether `MenuRef::click` updates `slot` / `carried` at once (the wheel reads them back between
  clicks) is the main thing to test: if not, the wheel moves at most one stack a step.

For the Horizon team: a client read of `Slot.mayPlace` / `getMaxStackSize` (the server has
`menu_slot_holds`), clicks from a screen hook, and `container_menu` for crafting tables / furnaces
would let this match 1.1.0 exactly.

## 1.2.1 (2026-12-04)

Zero's test of 1.2.0: the drags work, the wheel does nothing. Reading the f1bb66f source, the
wheel's path (`screen_mouse_scrolled_pre` fires before Horizon's own wheel handling; the slot
boxes, slot kinds and clicks are the ones the drags use; clicks are predicted at once) doesn't
show the fault, so 1.2.1:
- reads settings typed (`setting_bool` / `setting_choice`) instead of parsing `setting` text;
- adds an off-by-default **Debug Log** setting: each wheel event, the decision in the hook, the
  slot, stack, cursor, slot kind and every click with its result go to
  `%TEMP%\mousetweaks-debug.log`.
