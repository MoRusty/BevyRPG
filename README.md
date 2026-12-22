# BevyRPG

A 3D wuxia game in early development, made with Rust and [Bevy](https://bevy.org) 0.20.

So far it is a practice ground for movement and sword fighting. There is a training partner who fights back when struck, and two animals that qi has entered: a wolf that circles, bites and leaps, and a bull that gores and charges.

Nobody is ever invulnerable, you included. A blow lands if it touches the body, so you avoid it by not being there: duck, jump, roll or step aside.

## Running it

You need [Rust](https://rustup.rs) 1.97.1 or newer. It is developed on Windows.

```
cargo run
```

The first build takes a while. Add `--release` for the fastest version.

## Controls

| Key | Action |
|---|---|
| WASD | Move |
| Mouse | Look |
| Left click | Attack; keep clicking for a combo |
| Right click | Parry |
| Left Ctrl | Duck; attack while ducking for a low sweep |
| Space | Jump |
| Left Shift | Roll |
| Left Alt | Walk |
| Q, E or middle-drag | Turn the camera |
| Mouse wheel | Zoom |
| Tab | Switch to a free-flying camera and back |

In the free camera, WASD flies, Space and Left Ctrl go up and down, Left Shift goes faster and holding right click looks around.

## Code

| Path | What it holds |
|---|---|
| `src/sim` | The rules: movement, combat and collision. Runs without graphics |
| `src/input`, `src/player_control` | Keys and mouse, turned into what the player's character should do |
| `src/camera`, `src/view`, `src/hud` | Everything you see |
| `tools` | Scripts that prepare the animations and hitboxes |

Run the tests with `cargo test`.

## Credits

Characters, animals and animations are by [Quaternius](https://quaternius.com), released under CC0. Each folder in `assets/characters` lists its sources. Collision uses [Avian](https://github.com/avianphysics/avian).
