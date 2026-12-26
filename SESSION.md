# SESSION — mesmer-glass (tray applet)

## 2026-12-26 · 0.5.1: light like the other applets, INSTALLED (panel shows it after the next login)
- Owner: "the mesmer glass panel is heavy". It was built with libcosmic's `wgpu`, left from the old lens preview, which loads every graphics driver including the software one. Feature removed; nothing used it any more.
- Same offscreen panel: 100 MB (PSS) and 58 threads before, 17 MB and 22 threads after; popup looks the same (Mesmerize/dist-local/tray/re-new/glass.png). 10 tests pass. Rollback: Mesmerize/dist-local/rollback/mesmer-glass-applet-0.5.0. Not pushed.

## 2026-12-25 12:45 · 0.5.0: Magnify slider back, INSTALLED (panel shows it after the next login)
- Owner asked for it. Store key `magnify` 0.5 to 2, default 2; needs compositor mz28. Rollback: Mesmerize/dist-local/rollback/mesmer-glass-applet-0.4.1.
- Tested offscreen with the real panel: Mesmerize/dist-local/applets-check/mg5/all.png. Not pushed.

## 2026-12-22
- Name chosen by the owner: Mesmer Glass. Crate mesmer-glass-applet (libcosmic applet, path ../upstream/libcosmic, features applet-token, tokio, wgpu, winit, wayland).
- Shader copied from iced-glass-tester (src/shaders/header, lens_layer, fragment). The tester keeps its own copy; this crate is the successor.
- Panel button (symbolic icon, tooltip "Mesmer Glass") opens a popup with a live 320x200 lens preview and the controls: Refraction, Frost, Magnify, Tilt X/Y, Reveal, Shadow, Stack second lens. Animation frames run only while the popup is open.
- Built: cargo build --release exit 0 (build.log). Started standalone: no panic, log in evidence/run/applet-only.log.
- NOT verified: the panel button, the popup, and the glass in the popup. A plain standalone run does not show a window on the desktop (the applet is meant to live in the panel). Nothing installed and the panel was not changed.
- NOT built: refraction of real desktop windows. A panel applet can only draw inside its own surfaces. Refracting other windows needs a compositor pass in cosmic-comp (not started).
- Packaging not done: desktop file (data/mesmer-glass-applet.desktop, Exec placeholder @BINDIR@) and icon need install to ~/.local/bin and the hicolor icon path mesmer-glass-applet-symbolic.svg. Panel config change needs the owner's OK.

## Next
1. Owner decides: user-local install + add to the panel (changes panel config), or staging only.
2. Visual check of the panel button and popup once installed.
3. Decide the compositor path for refracting real windows.

## 2026-12-22 owner check round
- Sliders were 0/1 toggles: no .step() (iced default 1.0). Fixed: every slider uses tuned() in app.rs, step = range/400, plus plain mouse wheel (one step per notch, via mouse_area on_scroll; the stock slider only wheels with Ctrl). Build exit 0. Live drag and wheel NOT yet verified on the desktop.
- "Odd window": libcosmic's applet runtime (src/applet/mod.rs run()) makes a 48x48 toplevel when no panel socket is given (X_PRIVILEGED_WAYLAND_SOCKET is how cosmic-panel embeds applets). Run from a shell it is a normal window and the tiling manager places it. Not a tiling bug; not a panel widget in that run.
- Pop-out "bubble" animation: the owner says it is a notification-style pop-out coming at the viewer. Our applet has no zoom or pop-out animation. The only motion in our code was the lens drift, now frozen by default (Settings.drift = false, frames subscription off). The pop-out is not in libcosmic's applet code, the applet, cosmic-comp's spring animations, or cosmic-notifications as far as searched. Not located yet.
- 2026-12-22 installed for the owner's user (owner authorised): ~/.local/bin/mesmer-glass-applet, ~/.local/share/applications/mesmer-glass-applet.desktop, icon ~/.local/share/icons/hicolor/scalable/apps/mesmer-glass-applet-symbolic.svg. Added "mesmer-glass-applet" to the end of plugins_wings (backup plugins_wings.before-mesmer-glass). Verified: icon shows in the bottom-right panel after Power and the process runs from ~/.local/bin. Sliders, wheel and popup not yet checked by the owner.
- 2026-12-22 owner test round 2: (1) slider grip: iced slider.rs (libcosmic fork submodule, branch mesmerize/slider-grip, local commit only, not pushed) no longer ends the drag on CursorLeft/CursorEntered or when the pointer leaves the viewport; drag ends on button release. Note: this is the shared fork, so cosmic-settings built against it gets the same behaviour. (2) wheel: WHEEL_SCALAR 0.2 per notch (pixels /40 = notch). (3) preview refraction: the lens was 460x280 px, bigger than the 320x200 preview, so the rim was off-screen. lens_size() now caps the lens at 70% of its surface and scales the radius; the tester's 1280x800 window keeps its design size. Built, installed (identical hash). Panel respawns the applet on click; process stopped by PID for the swap. NOT verified live: drag past max, wheel feel, preview refraction.
- 2026-12-22 round 3 (owner): wheel too granular (1/2000 of range per notch) and sign backwards. Now 100 notches per full range, sign flipped (wheel up lowers). Drag still resets to 0 past the right edge (owner report). Not reproduced here: no mouse. Experiment: transparent margin 210x160 px around the popup content so the drag stays inside the surface. Owner to test. If the reset persists inside the margin, the cause is in how the Wayland surface reports positions past its edge, and the next step is a trace of raw pointer positions.
- 2026-12-22 round 4 (owner: slider grip still breaks, past the right edge). Reproduced in a nested stack (tools/drag-test.sh, tools/eidrag.c, owner's nested harness layout). Stock cosmic-comp: after a drag past the popup edge and release, the slider keeps following the pointer (0.289 after moving back). Cause: cosmic-comp has no implicit grab; the motion path and shell/focus/mod.rs update_pointer_focus re-pick the focus from the cursor and clear it outside any surface. Fix in the Mesmerize cosmic-comp repo, branch mesmerize/implicit-pointer-grab, commit 74e50392 (local, not pushed, NOT installed). With it: right edge 0.300, left edge 0.000, released drags stay put (runs 080530, 080606). Also: wheel 100 notches per range, sign flipped; popup toggle label beside its switch (installed). Not tested: wheel feel on the desktop, two sliders grabbed, real session (HDR/VRR stack unchanged).

- 2026-12-22 round 5 (owner: release still sticks, grab hand cursor stays, clicking the knob releases; clip/reset gone). Candidate cosmic-comp b2e1f005 (mesmerize/implicit-pointer-grab): held buttons as a set; release goes to press target; update_focus_state keeps press target. Staged dist-local/cosmic-comp-grab-fix-8ea78f39. Harness (control 74e50392 vs candidate, matched): right 0.300, left 0.000, outside 0.300 for both. Live stuck case NOT reproduced by harness, so the candidate is unproven against it. Applet trace build installed at ~/.local/bin/mesmer-glass-applet 5878e8c6. Not installed system-wide. Evidence evidence/review.html.

- 2026-12-22 round 6 (owner: the warning comes from how the applet is opened). Found: the live applet is panel-hosted (cosmic-panel spawns it with WAYLAND_SOCKET); the harness ran it standalone, which is why the harness never showed 'surface missing from known popups'. Harness now takes PANEL_CONF (tools/drag-test.sh) to run cosmic-panel with a copy of the owner's panel config. Probe (evidence/panel-probe/112857) renders the panel. Click at 982,768 opened the SOUND popup instead of Mesmer Glass, so the click target is not calibrated yet. Config copy removed afterwards.

## 2026-12-23 — 0.2.0: material chooser and shared settings (owner's first-task list, item 5, part 1)
- Owner chose: group by look; unported materials listed but greyed; LiquidGL is the only live material and the default.
- src/materials.rs: 48 materials in 7 look groups (pumice in Frosted & milky), store = cosmic-config net.mesmerize.Glass v1
  (material, refraction, frost, magnify, tilt_x, tilt_y, reveal, shadow), 4 unit tests. app.rs: Material / Lens tabs.
- Installed to ~/.local/bin/mesmer-glass-applet (atomic replace); the panel runs 0.1.0 until the next login.
- Nested test via cosmic-hdr nested-settings-test.sh NESTED_HOST=winit: the window is on the live desktop and the owner's
  real pointer can reach it, so click choreography there is not trustworthy; pictures labelled by content.
- NOT done: compositor glass (blur_effect.rs in cosmic-comp), eww widgets and the Mesmerize cursor reading the store.
  Next: compositor reads net.mesmerize.Glass and applies the LiquidGL lens to its glass surfaces; then eww; then cursor
  (only for the Mineral Glass default cursor).
- Evidence: evidence/chooser/review.html.

## 2026-12-23 — 0.2.1: Frost and Glass opacity are COSMIC's own; Colour fringe
- Owner: our Frost did nothing while COSMIC's frost works; tie them so one moves the other, and add COSMIC's glass
  opacity to the applet the same way.
- src/system.rs: reads/writes theme keys frosted (14 levels) and alpha_map (opacity by the rule Settings uses) of the
  dark and light theme and their builders; rebuilds both themes 180 ms after the last change; app.rs follows theme
  changes made elsewhere (system_theme_update; own echoes ignored for 700 ms). The old private store key frost is
  deleted at start. Colour fringe slider (store key aberration, default 0.2).
- 7 tests pass (one against a private XDG_CONFIG_HOME). Nested picture evidence/system-sliders/sheet.png shows the
  sliders; moving them was not driven there. Installed to ~/.local/bin/mesmer-glass-applet; runs from the next login.
- NOT done: Shadow has no effect outside the preview (compositor has no glass shadow yet).

## 2026-12-24 — 0.2.2: preview pane removed (owner: it was for testing)
- Popup = tabs + controls, with padding. src/glass.rs, src/shaders and the wgpu dependency removed (last in 411b8b3);
  no frame subscription any more. 7 tests pass. Nested pictures: Mesmerize dist-local/glass-round5/applet/.
- Installed to ~/.local/bin/mesmer-glass-applet; the panel uses it from the next login. Committed locally, not pushed.
- Shadow now reaches windows too (compositor mz16, Mesmerize repo).

## 2026-12-24 — 0.3.0: 44 materials can be chosen
- All but Slime, Riptide and Retro are live (compositor mz17). Popup 408 px wide, names in the text colour. 7 tests pass; clicks
  checked in a nested session (Mesmerize dist-local/glass-materials/ap-sheet.png). Installed; the panel uses it from the next login. Not pushed.

## 2026-12-24 — 0.3.1: "Play sweep" for LabradoriteGL
- Owner needs labradorite's live sweep and wanted only a toggle in this app (no speed or colour sliders). The switch shows under the
  chooser while LabradoriteGL is chosen; store key sweep (bool, default on). Needs compositor mz17.1 or mz19. 8 tests pass; the switch was
  clicked off and on in a nested session (Mesmerize dist-local/glass-sweep/). Installed; used from the next login. Not pushed.

## 2026-12-24 — 0.3.2: Refraction ends at 0.200
- Owner: above 0.200 the frame is clipped and titles and edges distort; below it is right. Slider and stored value stop there, as in
  the compositor (mz20). 8 tests pass. Installed; used from the next login. Not pushed.

## 2026-12-25 — 0.4.0: no Magnify slider, refraction to 0.300, the wheel works on Frost
- Owner: magnification fixed at 2, slider gone; refraction back to 0.300 now that the compositor's lens follows the window (mz24).
- Frost did not react to the wheel: a notch was 1/100 of the range, Frost has 14 levels, so it rounded back. Now one notch = one
  level; parts of a notch (fine wheels, trackpads) add up (system.rs frost_after).
- Found: every wheel event reaches an applet twice (winit and libcosmic each have a wl_pointer). is_twin() counts the pair once.
  Other sliders set the same value twice, so it does not show there.
- Tests 10/10; nested with the real panel: notches 5 -> 6 -> 8 -> 7, trackpad 9, three back 6. Evidence:
  Documents/Mesmerize/dist-local/lens-shape/review.html.
- Next: owner looks at it on the real screen.

## 2026-12-25
- 0.4.1: leaves quietly when the panel is gone (no core dump at logout). Tests 10/10, installed to ~/.local/bin, active after the next login. Not run in the nested logout test (that session did not show it).
