# Changelog

## 1.3.0
- Built for **Horizon Nightly 2026-12-04** (`8c40222`). The launcher refuses earlier versions on 12-04 ("made by an older tool"); this one is pinned to 12-04 and carries `uses.json` (made by Horizon's `cargo horizon-mod build`), so later Nightlies can build it without a rebuild while the API items it uses stay unchanged.
- Players still on Nightly 2026-11-22 keep 1.2.1.
- Compiled and unit-tested against the 12-04 SDK; not yet tested in game on 12-04.

## 1.2.1
- Reads its settings typed; adds the **Debug Log** setting (off by default).
- Confirmed working in game on Nightly 2026-11-22: drags and the wheel.

## 1.2.0
- The MCRE-Mods port rewritten on Horizon's mod API alone (no mixins), for Nightly 2026-11-22.
  The tweak logic is unchanged; the hooks, slot reads and clicks are the API's, and the settings
  are on Options > Mods > Mouse Tweaks.

## 1.1.0 (MCRE-Mods)
- The original Horizon port, a mixin mod for Nightly 2026-11-08.
