use bevy::prelude::*;

use crate::creature_creator::CreatureCreatorPlugin;

pub fn run() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Creature Creator - Creature Phase".to_string(),
                resolution: (1440, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(CreatureCreatorPlugin)
        .run();
}
