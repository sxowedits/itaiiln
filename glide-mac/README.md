# Glide for Mac

A liquid glass mouse cursor that glides. This is an unofficial macOS port of [fr4gout/glide](https://github.com/fr4gout/glide) 1.3.5, which is for Windows. The motion and the drawing are the original code; everything that talks to the system is new.

## Install

You need macOS 13 or newer, on Apple silicon or Intel. It is tested on macOS 15 and 26, on Apple silicon.

1. Open the newest green run of [Glide for Mac](../../../actions/workflows/glide-mac.yml), download **Glide-for-Mac** at the bottom of its page, and unzip it.
2. Open `Glide.dmg` and drag Glide to Applications.
3. Open it. The app is not signed with an Apple developer certificate, so macOS refuses the first time. Go to **System Settings → Privacy & Security**, scroll down and choose **Open Anyway**.

Or build it yourself. This needs [Rust](https://rustup.rs) and Apple's command line tools (`xcode-select --install`):

```sh
cd glide-mac
sh build.sh
open dist/Glide.app
```

Glide then lives in the menu bar. Open the app a second time, or choose **Settings** in its menu, for the app window.

## Shortcuts

| Keys | What they do |
|:--|:--|
| Control + Option + G | Glide on or off |
| Control + Option + = or - | Bigger or smaller |
| Control + Option + F | Start or stop the focus timer |
| Control + Option + M | Mute or unmute the microphone |

## Permissions

Glide needs none to work. Only **Bend what is behind** (under Cursor, while Glass is chosen) needs **Screen Recording**, because real glass has to see what it bends. It is off at first, and the glass is clear without it. After you allow it, quit Glide and open it again. macOS shows its recording sign while this is on. The picture stays in memory and is never stored or sent.

Glide never learns which keys you press, never reads what you copy, never listens to the microphone, and makes no internet connections.

## What is different from Windows

- **No updates by themselves.** The original's updates are Windows programs.
- **The mic badge knows only the Mac's own microphone switch**, not the mute button inside a call app.
- **The menu bar icon opens a menu** instead of the small glass panel.
- **Recordings and screenshots show Glide.** There is no "One window" choice.
- **No delay** is still drawn in a window of ours, so it can be one frame behind the mouse. On Windows it becomes the system cursor itself.
- Cursors that an app made itself, and apps that say they are games, keep the normal cursor.

Hiding the normal cursor from behind another app uses a private macOS function, as macOS has no public one. So this cannot go into the App Store, and a future macOS could break it. If Glide quits or crashes, macOS brings the normal cursor back.

`Glide.app/Contents/MacOS/Glide --probe` prints what your Mac lets Glide do, which helps when something does not work.

## Licence

MIT, like the original. Copyright (c) 2026 fr4gout. The font is Onest, under the SIL Open Font License.
