# BevyRPG

A 3D wuxia game in early development, made with Rust and [Bevy](https://bevy.org) 0.20.

So far it is a test ground for combat. You start in a walled village, with one villager and a training partner who fights back when struck. Beasts can't come in. Outside the gate, the further north you go, the worse it gets:

| Beast | Where | What it does |
|---|---|---|
| Qi wolf | Near the gate | Circles, bites, leaps |
| Qi bat | Among the trees | Swoops, slashes with its wings |
| Qi bull | Open ground | Gores, charges |
| Qi spider | Deep in the trees | Stabs with its front legs, pounces |
| Dragon | The far north | Wing slash, gusts of wind, bite, dive. A whole realm above you |

Nobody is ever invulnerable, you included. A blow lands if it touches the body, so you avoid it by not being there: duck, jump, roll or step aside. Trees and rocks stop wind and sword waves.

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
| R | Stab dash: a long lunge |
| F | Leaping slash: jump in and cut down |
| C | Sword wave: a slash of qi that flies ahead |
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
| `tools` | Scripts that prepare the animations, hitboxes and buildings |

Run the tests with `cargo test`.

## Credits

Characters, animals, buildings, trees and animations are by [Quaternius](https://quaternius.com), released under CC0. `assets/village` and each folder in `assets/characters` list their sources. Collision uses [Avian](https://github.com/avianphysics/avian).
