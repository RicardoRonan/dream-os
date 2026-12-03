# Panel animations

COSMIC 1.11 has no setting for launcher or App Library open animation. Dream OS
builds local patched binaries from pinned upstream commits. The system binaries
in `/usr/bin` stay untouched.

| Surface | Trigger | Motion | Binary |
| --- | --- | --- | --- |
| Launcher | `Super`, `/`, `Super+Space` | 200ms fade + 8px upward slide | `~/.local/bin/cosmic-launcher` |
| Alt+Tab switcher | `Alt+Tab`, `Shift+Alt+Tab` | 140ms fade + settle | same launcher binary |
| App Library | `Super+A` | 200ms fade + 8px upward slide | `~/.local/bin/cosmic-app-library` |
| Dismiss | `Escape`, `Super` again, `Super+A` again, click outside, app launch | immediate | same binaries |

Open motion uses an ease-out cubic curve (`1 - (1 - t)^3`). Frame ticks run
only while that transition is active, at 16ms, so an idle desktop pays no
extra cost.

## Close

Dismiss stays one frame. A mirrored close would be the same curve, at most
200ms, the 8px inset played backwards, and the same background and border
alpha fading out. That cannot be done cleanly on these pinned commits.

`hide()` calls `destroy_layer_surface`. The compositor unmaps the layer in
that commit. There is no exit transition on the layer shell, and these
binaries have no public surface-alpha control. The open fade only multiplies
the panel background and border. Icons and labels stay opaque, so they would
still pop off on the destroy frame.

Delaying destroy long enough to fade would keep the surface mapped:

- The launcher takes exclusive keyboard input until it is destroyed. A 200ms
  hold steals keys from the app just launched, and from the window selected
  with Alt+Tab.
- The App Library layer covers the screen. Clicks land on it until destroy.
- App Library also hides on layer `Unfocused` and `Done`. `Done` means the
  compositor has already dropped the surface, so a client fade cannot run.

Close, Escape, and Alt+Tab release stay immediate. Open and the 140ms
Alt+Tab settle are unchanged. No bounce, scale, or matrix transform was
added, and no timer runs while the surfaces are hidden.

## Install

```bash
just panel-open-animation       # both surfaces
just launcher-alt-tab           # launcher only
just app-library-open-animation # App Library only
```

Each script checks the installed package version against its pinned commit.

## Check and remove

```bash
bash scripts/launcher-alt-tab-animation.sh status
bash scripts/app-library-open-animation.sh status
just panel-open-animation-off
```

Rollback removes only the local binaries and marker files. Next launch uses the
stock binaries again. Close has no separate patch, binary, or marker.

```bash
just launcher-alt-tab-off           # stock launcher
just app-library-open-animation-off # stock App Library
just panel-open-animation-off       # both
```

## Reduced motion

Nothing the patched binaries can read asks them to skip motion, and COSMIC
has no switch for it. Dream OS does not add one. The 200ms open and 140ms
Alt+Tab settle stay as they are.

Checked on this session (29 Nov 2026):

- `org.freedesktop.portal.Settings.Read` of
  `org.freedesktop.appearance` `reduced-motion` returns NotFound.
  `xdg-desktop-portal-cosmic` does not publish that key. ReadAll on the
  appearance namespace returns `color-scheme`, `contrast`, and
  `accent-color` only.
- COSMIC Settings Accessibility is screen reader, magnifier, high contrast,
  and color filters. The settings binary has no reduced-motion or
  enable-animations string.
- `org.gnome.desktop.interface enable-animations` exists and is `true` here,
  including through the portal. COSMIC does not surface that key, and
  `cosmic-launcher` / `cosmic-app-library` do not read it. Wiring it up
  would follow a hidden GNOME value, not a COSMIC control.

## Pinned commits

- `cosmic-launcher`: `29c1bac`
- `cosmic-app-library`: `90c399d`

When Pop!_OS updates either package, rebase the matching patch and update the
commit in its script.
