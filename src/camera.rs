use bevy::prelude::*;

pub use isometric_camera::{
    camera_mode_input, camera_zoom_input, follow_camera, spawn_camera, CameraFocus, CameraMode,
    CameraRig, MainCamera,
};

use crate::player::{LogBody, LogInteraction, Player};

const BIND_FOCUS_ZOOM: f32 = 0.48;

pub fn update_camera_focus(
    interaction: Res<LogInteraction>,
    mut rig: ResMut<CameraRig>,
    mut focus: ResMut<CameraFocus>,
    players: Query<(&Player, &Transform)>,
    logs: Query<&Transform, (With<LogBody>, Without<MainCamera>)>,
) {
    rig.zoom_input_enabled = interaction.held_log.is_none();

    let Ok((player, player_transform)) = players.single() else {
        return;
    };

    focus.target = player_transform.translation;
    focus.heading = player.facing;
    focus.zoom_override = None;
    focus.mode_override = None;

    if !interaction.bind_mode {
        return;
    }

    focus.mode_override = Some(CameraMode::Isometric);
    if let Some(log) = interaction.bind_focus {
        if let Ok(log_transform) = logs.get(log) {
            focus.target = log_transform.translation;
            focus.zoom_override = Some(BIND_FOCUS_ZOOM);
        }
    }
}
