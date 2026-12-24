# BevyRPG

A 3D wuxia game in early development, made with Rust and [Bevy](https://bevy.org) 0.20.

So far it is a test ground for xianxia combat: weighty swordplay that builds up qi, and techniques that spend it. You start in a walled village, with one villager and a training partner who fights back when struck. Beasts can't come in. Outside the gate, the further north you go, the worse it gets:

| Beast | Where | What it does |
|---|---|---|
| Qi wolf | Near the gate | Circles, bites, leaps |
| Qi bat | Among the trees | Swoops, slashes with its wings |
| Qi bull | Open ground | Gores, charges |
| Qi spider | Deep in the trees | Stabs with its front legs, pounces |
| Dragon | The far north | Wing slash, gusts of wind, bite, dive. A whole realm above you |

Nobody is ever invulnerable, you included. A blow lands if it touches the body, so you avoid it by not being there: duck, jump, roll or step aside. Trees and rocks stop wind and sword waves.

## Fighting

- **Qi** is the three jewels above your health. Hits, parries and narrow dodges fill them; techniques spend them. Light blows can't knock you out of a technique, but they still hurt.
- **Posture** is the yellow bar. Blows and parries shake it, and rest restores it. Once it fills, its owner is wide open: attack from close by to execute them.
- **Slipping a blade** means letting it pass within a hand's width. Time slows for a moment and you gather qi. Attack right after it for a counter that closes the gap by itself.
- **Cuts are loaded.** The first click cuts at once. Up to three more line up behind it, shown as marks near the bottom of the screen, and each follows as soon as your body is ready. Dodging, jumping, parrying or getting hurt clears them.
- **Distance matters.** A cut hits hardest with the fast outer part of the blade, up to 30% harder than usual, and as much as 30% softer when you crowd in close. Thrusts and techniques hit the same from anywhere.
- **Moves flow into each other.** You can dodge out of a wind-up and soon after a cut, but not while the blade is moving. A swing keeps your running speed, a combo carries on after a sidestep, and attacking out of a roll cuts up from the ground.

Mix light and heavy cuts in any order:

| Load | What comes of it |
|---|---|
| Light ×4 | A quick combo, ending in a whole turn |
| Heavy ×3 | A slow, wide combo, ending in a leap and an overhead blow |
| Light, heavy | A rising cut that throws your opponent off their feet |
| Light ×2, heavy | An overhead cleave |
| Light ×3, heavy | Two whole turns through everyone around |
| Heavy, light | Back into the quick combo |
| Light, at a run | A long, low bound |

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
| Left click | Light cut |
| Right click | Heavy cut |
| Q | Parry |
| R | Stab dash: a long lunge |
| F | Leaping slash: jump in and cut down |
| C | Sword wave: a slash of qi that flies ahead (half a breath) |
| 1 | Moon Tide: three great waves (1 breath) |
| 2 | Falling Lotus: two turns that cut all around (1 breath) |
| 3 | Heaven Splitter: a leap, and a sword as long as a house (2 breaths) |
| 4 | Myriad Swords: sixteen flying swords that seek out enemies (3 breaths) |
| Left Ctrl | Duck; attack while ducking for a low sweep |
| Space | Jump |
| Left Shift | Sidestep; press again to roll, or while ducking to roll at once |
| Left Alt | Walk |
| Z, X or middle-drag | Turn the camera |
| Mouse wheel | Zoom |
| Tab | Switch to a free-flying camera and back |

In the free camera, WASD flies, Space and Left Ctrl go up and down, Left Shift goes faster and holding right click looks around.

## Code

| Path | What it holds |
|---|---|
| `src/sim` | The rules: movement, combat and collision. Runs without graphics |
| `src/input`, `src/player_control` | Keys and mouse, turned into what the player's character should do |
| `src/camera`, `src/view`, `src/hud` | Everything you see |
| `src/sound.rs` | Everything you hear |
| `tools` | Scripts that prepare the animations, hitboxes and buildings. The `forge_*` ones make the techniques, swords and sounds from scratch, with Blender's Python |

Slow motion, camera moves and lens effects can be turned down in `CinemaSettings`.

Run the tests with `cargo test`.

## Credits

Characters, animals, buildings, trees and animations are by [Quaternius](https://quaternius.com), released under CC0. `assets/village` and each folder in `assets/characters` list their sources. Collision uses [Avian](https://github.com/avianphysics/avian), and particles use [Hanabi](https://github.com/djeedai/bevy_hanabi).
