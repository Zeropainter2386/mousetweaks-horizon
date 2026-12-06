# Mouse Tweaks for Horizon (mod API)

Inventory mouse tweaks: drag to place, gather or quick-move items, and use the wheel to move items
one at a time. A port of [Mouse Tweaks](https://github.com/YaLTeR/MouseTweaks) by Ivan Molodetskikh
(YaLTeR), from the MCRE-Mods Horizon port, rewritten on Horizon's mod API (no mixins) for **Horizon Nightly 2026-12-04** (8c40222, mod API 0.2). For Nightly 2026-11-22 use version 1.2.1.

Unofficial: not made or supported by the original authors or the Horizon team.

## Install

**From the launcher (recommended):** select your instance, then **Mods > Add from GitHub**, paste
`https://github.com/Zeropainter2386/mousetweaks-horizon` and confirm (it isn't reviewed by the Horizon team, so
the launcher asks you to allow native code once). Then **Mods > Build**. The launcher can update it
from later releases.

Command line: `horizon-launcher mods add-github https://github.com/Zeropainter2386/mousetweaks-horizon --trust-native-code`

**By hand:** download `mousetweaks-<version>.hmod` from [Releases](../../releases), put it in
`%APPDATA%\horizon\horizon-native-mods\` (remove older `mousetweaks-*.hmod`), add the line
`mod.mousetweaks:true` to `%APPDATA%\horizon\horizon-mods.txt`, then **Mods > Build**.

If Build can't download the SDK, start the launcher with the mirror (PowerShell):
`$env:HORIZON_SDK_BASE = "https://horizon-mirror.nikitagrimm.de"; horizon-launcher`

## What it does (Options > Mods > Mouse Tweaks to turn each on or off)

- **RMB Tweak**: hold a stack, hold the right button and drag over slots: one item in each.
- **LMB Tweak With Item**: pick up a stack, hold the left button and drag over slots with the same
  item: they gather into your hand. With **Shift**: each slot you pass is quick-moved.
- **LMB Tweak Without Item**: empty hand, **Shift + left** drag: every slot passed is quick-moved.
- **Wheel Tweak**: the wheel over a stack moves items one at a time to the other side of the menu
  (down to push, up to pull; the direction, order and scaling are settings). It does nothing while
  you hold a stack on the cursor, as in the original.
- **Debug Log** (off by default): writes each wheel step to `%TEMP%\mousetweaks-debug.log`.

Turn off Horizon's own **Options > Extras > Mouse Tweaks**, or both act.

## Limits

- No tweaks in the creative inventory, crafting tables, furnaces, villagers, workstations or
  mount inventories: the mod API doesn't give a client those menus' clicks.
- Slot rules (what a slot accepts) are approximated; the game's own prediction refuses the rest.
- Clicks happen one frame after the mouse event.

## Building from source

The mod is the folder [`mousetweaks/`](mousetweaks): a Horizon mod folder (`horizon-mod.toml`, `Cargo.toml`,
`Cargo.lock`, `src/`, `assets/`). Pack it with `python tools/pack_hmod.py mousetweaks out/mousetweaks.hmod`; the
launcher compiles it on **Mods > Build**. It uses the mod API only (no `[[native.mixin]]` rows), so no
horizon-mixins tool is needed. [`mousetweaks/PORT-NOTES.md`](mousetweaks/PORT-NOTES.md) says what changed from the
port it is based on.

## Licence and credits

BSD 3-Clause, as the original ([LICENSE](LICENSE), [NOTICE](NOTICE)).

- **Mouse Tweaks** by Ivan Molodetskikh (YaLTeR), BSD 3-Clause.
- **Horizon port 1.1.0**: MCRE-Mods (DeportedToHell; taken from voltzz900/MCRE-Mods).
- **Mod API rewrite**: Zeropainter2386.

See [CHANGELOG.md](CHANGELOG.md) for the versions.
