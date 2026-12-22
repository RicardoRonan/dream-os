# Cutefish-style lock and login screens

Status: accepted for implementation. Date: 2026-12-04.

## Context

Dream OS currently uses the stock COSMIC lock screen (`System(LockScreen)`) and
the stock COSMIC greeter. The Cutefish layout we selected is a full-screen
composition with:

- date and large clock at the top center;
- a centered vertical auth stack (avatar, display name, glass password pill,
  fingerprint/password hint);
- a now-playing card near the bottom;
- power/session controls in the bottom corners.

The selected visual reference is option **B** with the media card. It is
implemented as a patch to `cosmic-greeter`, not as a separate lock client.

## Goals

- Apply the same Cutefish-style composition to the lock screen and the
  boot/login greeter.
- Keep the current COSMIC authentication stack unchanged: PAM, fingerprint,
  password fallback, keyring unlock, session lock, user switching, on-screen
  keyboard, accessibility, suspend, and multi-monitor locking.
- Follow the current wallpaper and adapt the scrim for readability.
- Add a lock-screen media card backed by MPRIS.
- Make install/rollback version-aware and fail closed.

## Non-goals

- Replacing the compositor, PAM, greetd, or cosmic-session.
- A standalone session-lock client.
- Media controls on the login greeter.
- New lock/unlock animations beyond what the existing greeter does.
- Changing lock shortcuts or the authentication protocol.
- Changing the rice flavour.

## Decisions

- **Patch target:** `cosmic-greeter` at the installed source commit
  (`d01786a`, COSMIC 1.12.0 at the time of writing). The build command resolves
  the commit from the installed package instead of hardcoding it.
- **Scope:** lock screen and login greeter.
- **Scrim:** adaptive, based on wallpaper luminance. White text remains the
  default; light wallpapers get a stronger dark veil rather than a light-text
  inversion.
- **Media:** lock screen only. The login greeter runs before a user session,
  so it hides the media card.
- **Layout:** option B with media.

## Architecture

A new patch, `patches/cosmic-greeter-cutefish.patch`, touches only presentation
code:

- `src/locker.rs` — full-screen lock view and lock-specific media subscription.
- `src/greeter.rs` — login view with the same composition and the existing user
  picker.
- `src/cutefish.rs` — shared layout constants, adaptive-scrim decision, and
  MPRIS presentation state.
- `i18n/en/cosmic_greeter.ftl` — media labels if any new strings are required.

Authentication code, PAM conversations, greetd IPC, session-lock protocol
handling, and keyring behavior are not modified.

### Layout tokens

| Token | Value |
|---|---|
| Clock | 84px, semibold, letter spacing 3.5px |
| Date | 20px, semibold, muted white |
| Clock top | 8.5vh, clamped so it clears small screens |
| Avatar | 64px lock, 78px login |
| Display name | 16px semibold |
| Auth stack | centered horizontally, around 54–56% viewport height |
| Password pill | 240–300px wide, 32–42px tall, fully rounded |
| Hint | 13px muted white |
| Media card | 380px max width, 72px tall, 16px radius |
| Media position | centered, above the bottom controls |
| Bottom controls | 30px hit targets, 20px glyphs, 20–32px edge inset |
| Card radius | 16px |
| Glass | translucent white fill, 1px light border, backdrop blur |

The password pill and media card use the same glass treatment. All icons are
drawn as SVG, not font glyphs, so baseline alignment is stable.

### Lock screen flow

1. The compositor keeps the current wallpaper behind the lock surface.
2. Each output gets a full-screen lock surface. The auth surface is no longer
   constrained to the 866px horizontal card.
3. The lock view draws the adaptive scrim, clock/date, auth stack, media card,
   and bottom controls.
4. Existing secure input, fingerprint prompt, caps-lock, and error states keep
   their behavior and are restyled in place.
5. Media state is read from the user session bus and updates without blocking
   authentication.

### Login flow

1. The greeter keeps its existing user selection and greetd/PAM flow.
2. The same clock/avatar/name/pill layout is used.
3. The user selection row is placed above the avatar.
4. The adaptive scrim uses the selected user's wallpaper and updates when the
   selection changes.
5. The media card is not shown.

### Adaptive scrim

- Read the current wallpaper source from the existing `cosmic-bg` config state.
- Decode a small sample (for example 64×36) off the UI thread.
- Compute average relative luminance.
- Choose a scrim alpha range:
  - dark wallpaper: lighter veil so the image remains visible;
  - light wallpaper: stronger veil so white text and controls keep contrast.
- Cache by wallpaper path/modification time and output/theme mode.
- If decoding or sampling fails, use a fixed dark veil.
- If one output cannot be sampled, only that output falls back; other outputs
  keep their adaptive value.

### MPRIS media

- Connect to the session bus with `zbus`.
- Discover `org.mpris.MediaPlayer2.*` names.
- Prefer a player in `Playing`, then `Paused`; ignore stopped/no-metadata
  players.
- Show album art, title, and artist when available.
- Gate previous/play-pause/next on the player's advertised capabilities.
- Update on `PropertiesChanged`; a low-frequency poll is a fallback.
- If artwork fails, show a music-note tile.
- If no player exists, remove the media card without leaving a gap.
- Media failures never block or delay authentication.

## Build and install

Add a Rust CLI command:

```bash
dream lock-screen build
dream lock-screen install
dream lock-screen status
dream lock-screen revert
```

- `build`:
  - resolve the installed `cosmic-greeter` commit;
  - fetch that exact source into the Dream OS cache;
  - apply the patch with a fail-closed check;
  - run `cargo build --release --locked`.
- `install`:
  - require root;
  - back up `/usr/bin/cosmic-greeter` to
    `/usr/bin/cosmic-greeter.dream-os.bak`;
  - write a marker containing the patched commit;
  - stage the binary and rename it into place atomically;
  - never restart the display manager automatically.
- The new lock UI applies on the next lock. The new login UI applies after
  logout/reboot (or an explicit greeter restart).
- `status` reports installed version, marker commit, source commit, and backup
  presence.
- `revert` restores the backup, removes the marker, and leaves the display
  manager running.

The command refuses to install when:

- the installed package commit cannot be determined;
- the patch does not apply;
- the build fails;
- the backup cannot be created.

## Failure and recovery

- Patch/build failure: no write to `/usr/bin`; existing greeter stays.
- Install rename failure: staged binary is discarded; backup stays.
- Broken lock/login: TTY recovery restores the backup:
  ```bash
  sudo cp /usr/bin/cosmic-greeter.dream-os.bak /usr/bin/cosmic-greeter
  sudo systemctl restart cosmic-greeter
  ```
- Wallpaper/scrim failure: fixed dark veil.
- Media failure: media card hidden; auth unaffected.
- Multi-monitor partial failure: per-output fallback.

## Security constraints

- No change to PAM services or conversation code.
- No new privileged helper running as root beyond the existing greeter binary.
- The login greeter must not read user media or session-bus data.
- Artwork loading must reject unsupported/local-only sources safely and never
  block the UI thread.
- The install command refuses unsupported versions instead of guessing.

## Testing

Unit tests:

- luminance to scrim selection, including dark/light/busy samples;
- MPRIS player selection and capability gating;
- media metadata fallback;
- layout constants and icon sizing;
- patch/version selection and marker parsing.

Build tests:

- patch applies cleanly at `d01786a`;
- `cargo build --release --locked` succeeds;
- `dream lock-screen build` refuses an unknown commit.

Manual session tests:

- lock and login;
- dark, light, and busy wallpapers;
- media playing, paused, stopped, no player, missing artwork;
- password unlock and keyring unlock;
- fingerprint prompt and password fallback;
- caps-lock and failed-password states;
- multi-monitor lock with different wallpapers;
- on-screen keyboard, accessibility, suspend;
- `dream lock-screen revert` restores stock lock/login.

## Acceptance criteria

- Lock and login match the approved B composition on dark and light wallpapers.
- Text remains readable without manual tuning.
- Password, fingerprint, keyring, user switching, OSK, and session lock work.
- Media card appears only on the lock screen, follows the active player, and
  never blocks authentication.
- Patch/build/install fails closed; rollback restores stock behavior.
- `dream lock-screen status` reports a clear version/backup state.

## Repo changes

- `patches/cosmic-greeter-cutefish.patch`
- `patches/registry.toml` greeter entry
- `crates/dream-core` / `crates/dream-cli`: lock-screen build/install/status/revert
- `docs/greeter.md`, `docs/rust.md`
- tests for scrim selection, MPRIS state, patch selection, and command safety

## Open questions

None. Layout, scope, adaptive scrim, media placement, and implementation route
are decided.
