//! What a fight sounds like. Reads simulation state, never changes it.

use bevy::{audio::Volume, prelude::*};

use crate::sim::{
    Action, Broken, Clip, Evaded, Flying, FlyingSword, Hit, Parried, Player, Position, Slipped,
    Species, Stage, Weapon,
};

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bank>()
            .add_systems(Startup, blow_wind)
            .add_systems(Update, (swings, blows, qi));
    }
}

/// Several takes of whatever is heard often.
#[derive(Resource)]
struct Bank {
    swing: [Handle<AudioSource>; 3],
    heavy_swing: [Handle<AudioSource>; 3],
    hit: [Handle<AudioSource>; 3],
    heavy_hit: [Handle<AudioSource>; 3],
    parry: [Handle<AudioSource>; 3],
    wave: [Handle<AudioSource>; 3],
    launch: [Handle<AudioSource>; 3],
    charge: Handle<AudioSource>,
    boom: Handle<AudioSource>,
    broken: Handle<AudioSource>,
    execute: Handle<AudioSource>,
    slip: Handle<AudioSource>,
    wind: Handle<AudioSource>,
}

impl FromWorld for Bank {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        let one = |name: &str| assets.load(format!("sounds/{name}.wav"));
        let takes = |name: &str| std::array::from_fn(|take| one(&format!("{name}_{take}")));
        Self {
            swing: takes("swing"),
            heavy_swing: takes("heavy_swing"),
            hit: takes("hit"),
            heavy_hit: takes("heavy_hit"),
            parry: takes("parry"),
            wave: takes("wave"),
            launch: takes("launch"),
            charge: one("charge"),
            boom: one("boom"),
            broken: one("break"),
            execute: one("execute"),
            slip: one("slip"),
            wind: one("wind"),
        }
    }
}

fn blow_wind(bank: Res<Bank>, mut commands: Commands) {
    commands.spawn((
        Name::new("Wind"),
        AudioPlayer::new(bank.wind.clone()),
        PlaybackSettings::LOOP.with_volume(Volume::Decibels(-22.0)),
    ));
}

/// Plays sounds as they are heard from where the player stands.
#[derive(bevy::ecs::system::SystemParam)]
struct Ears<'w, 's> {
    commands: Commands<'w, 's>,
    bank: Res<'w, Bank>,
    player: Query<'w, 's, &'static Position, With<Player>>,
    clock: Res<'w, Time<Virtual>>,
    count: Local<'s, u32>,
}

impl Ears<'_, '_> {
    /// One of several takes, never the same twice in a row.
    fn take(
        &mut self,
        takes: impl Fn(&Bank) -> &[Handle<AudioSource>; 3],
        at: Vec3,
        decibels: f32,
    ) {
        let index = *self.count as usize % 3;
        let sound = takes(&self.bank)[index].clone();
        self.play(sound, at, decibels);
    }

    fn play(&mut self, sound: Handle<AudioSource>, at: Vec3, decibels: f32) {
        /// Metres beyond which nothing is heard.
        const FAR: f32 = 32.0;
        let away = self.player.single().map_or(0.0, |ears| ears.0.distance(at));
        if away > FAR {
            return;
        }
        *self.count = self.count.wrapping_add(1);
        // A semitone or so either way.
        let off = (*self.count as f32 * 0.618).fract() * 2.0 - 1.0;
        // Deeper while time runs slow.
        let slow = self.clock.relative_speed().max(0.05).powf(0.3);
        self.commands.spawn((
            AudioPlayer::new(sound),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Decibels(decibels - away * 0.8))
                .with_speed((1.0 + 0.05 * off) * slow),
        ));
    }
}

/// Seconds into the clip that have been heard, for each swinger.
#[derive(Component)]
struct Heard(usize, f32);

type Swinger = (
    Entity,
    &'static Species,
    &'static Action,
    &'static Weapon,
    &'static Position,
    Option<&'static mut Heard>,
);

fn swings(mut ears: Ears, mut swingers: Query<Swinger>) {
    for (who, species, action, weapon, at, heard) in &mut swingers {
        let Action::Swinging {
            attack, elapsed, ..
        } = action
        else {
            if heard.is_some() {
                ears.commands.entity(who).remove::<Heard>();
            }
            continue;
        };
        let since = heard
            .as_ref()
            .filter(|heard| heard.0 == *attack && heard.1 <= *elapsed)
            .map_or(-1.0, |heard| heard.1);
        match heard {
            Some(mut heard) => *heard = Heard(*attack, *elapsed),
            None => {
                ears.commands.entity(who).insert(Heard(*attack, *elapsed));
            }
        }
        let swing = weapon.attack(*attack);
        let reached = |moment: f32| since < moment && moment <= *elapsed;
        for cut in swing.cuts {
            // The rush of air comes just ahead of the blade.
            if reached((cut.from - 0.05).max(0.0)) {
                if cut.force.weight > 0.75 || *species == Species::Dragon {
                    ears.take(|bank| &bank.heavy_swing, at.0, -7.0);
                } else {
                    ears.take(|bank| &bank.swing, at.0, -9.0);
                }
            }
        }
        if swing.qi >= 1.0 && reached(0.0) {
            let charge = ears.bank.charge.clone();
            ears.play(charge, at.0, -9.0);
        }
        if swing.clip == Clip::HeavenSplitter && reached(1.17) {
            let boom = ears.bank.boom.clone();
            ears.play(boom, at.0, 0.0);
        }
    }
}

fn blows(
    mut ears: Ears,
    mut hits: MessageReader<Hit>,
    mut parries: MessageReader<Parried>,
    mut broken: MessageReader<Broken>,
    swingers: Query<(&Action, &Weapon)>,
    places: Query<&Position>,
) {
    // Many at once would only be louder, not better.
    for hit in hits.read().take(4) {
        let executing = swingers.get(hit.attacker).is_ok_and(|(action, weapon)| {
            matches!(action, Action::Swinging { attack, .. }
                if weapon.attack(*attack).clip == Clip::Execution)
        });
        if executing && hit.weight >= 1.0 {
            let execute = ears.bank.execute.clone();
            ears.play(execute, hit.point, -1.0);
        } else if hit.weight > 0.75 {
            ears.take(|bank| &bank.heavy_hit, hit.point, -4.0);
        } else {
            ears.take(|bank| &bank.hit, hit.point, -6.0);
        }
    }
    for parry in parries.read() {
        ears.take(|bank| &bank.parry, parry.point, -4.0);
    }
    for broken in broken.read() {
        if let Ok(at) = places.get(broken.who) {
            let sound = ears.bank.broken.clone();
            ears.play(sound, at.0, -2.0);
        }
    }
}

fn qi(
    mut ears: Ears,
    mut slipped: MessageReader<Slipped>,
    mut evaded: MessageReader<Evaded>,
    places: Query<&Position>,
    waves: Query<&Flying, Added<Flying>>,
    swords: Query<&FlyingSword>,
    mut flying: Local<usize>,
) {
    for slip in slipped.read() {
        if let Ok(at) = places.get(slip.who) {
            let sound = ears.bank.slip.clone();
            ears.play(sound, at.0, -5.0);
        }
    }
    // Cloth snapping as someone throws themselves aside.
    for evaded in evaded.read() {
        if let Ok(at) = places.get(evaded.who) {
            ears.take(|bank| &bank.swing, at.0, -15.0);
        }
    }
    for wave in &waves {
        let (left, right) = wave.ends(wave.ahead);
        ears.take(|bank| &bank.wave, left.midpoint(right), -6.0);
    }
    let away = swords
        .iter()
        .filter(|sword| sword.stage == Stage::Flying)
        .count();
    if away > *flying
        && let Some(sword) = swords.iter().find(|sword| sword.stage == Stage::Flying)
    {
        ears.take(|bank| &bank.launch, sword.middle, -10.0);
    }
    *flying = away;
}
