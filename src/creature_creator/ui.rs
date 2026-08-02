//! egui side panel: instructions and a small live inspector.

use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};

use super::simulate::Sim;
use super::{AttachKind, ContextMenu, Creature, IoStatus, PartId, Symmetry, UiWantsPointer};

pub fn creator_panel(
    mut contexts: EguiContexts,
    mut creature: ResMut<Creature>,
    mut menu: ResMut<ContextMenu>,
    mut symmetry: ResMut<Symmetry>,
    mut sim: ResMut<Sim>,
    mut io: ResMut<IoStatus>,
    mut ui_wants: ResMut<UiWantsPointer>,
) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    egui::Window::new("Creature Creator")
        .default_pos((16.0, 16.0))
        .resizable(false)
        .show(ctx, |ui| {
            ui.label("Creature phase — build a body on a spine.");
            ui.separator();
            ui.label("Left-drag joint ends: lengthen / shorten");
            ui.label("Shift + drag any joint: move it (chain follows)");
            ui.label("Scroll over a joint: thicken that joint");
            ui.label("Drag an attachment: rotate it on the surface");
            ui.label("Shift + drag an attachment: roll it");
            ui.label("Scroll over an attachment: move it in / out");
            ui.label("Right-click a joint: branch / attach / nodes");
            ui.label("Middle-drag: orbit  ·  Shift+middle: pan  ·  wheel: zoom");
            ui.separator();

            let mut sim_on = sim.enabled;
            if ui.checkbox(&mut sim_on, "Movement simulator").changed() {
                sim.enabled = sim_on;
                if sim_on {
                    sim.time = 0.0;
                }
                creature.dirty = true;
            }
            if sim.enabled {
                ui.label("Previewing walk — editing paused.");
            }
            ui.separator();

            ui.label("Symmetry:");
            if ui
                .checkbox(&mut symmetry.spine, "Mirror across spine (left / right)")
                .changed()
            {
                creature.dirty = true;
            }
            ui.separator();

            let spine = &creature.parts[0];
            let avg = spine.radii.iter().sum::<f32>() / spine.radii.len() as f32;
            let mirrored = creature.parts.iter().filter(|p| p.is_derived()).count();
            ui.label(format!("Vertebrae: {}", spine.joints.len()));
            ui.label(format!("Avg thickness: {:.2}", avg));
            ui.label(format!(
                "Parts: {} ({} mirrored)",
                creature.parts.len(),
                mirrored
            ));

            if !creature.attachments.is_empty() {
                ui.separator();
                ui.label(format!("Attachments: {}", creature.attachments.len()));
                let mut remove: Option<usize> = None;
                for i in 0..creature.attachments.len() {
                    let kind = creature.attachments[i].kind;
                    ui.horizontal(|ui| {
                        ui.label(kind.label());
                        let mut size = creature.attachments[i].size;
                        if ui
                            .add(egui::Slider::new(&mut size, 0.05..=0.5).show_value(false))
                            .changed()
                        {
                            creature.attachments[i].size = size;
                            creature.dirty = true;
                        }
                        let mut off = creature.attachments[i].offset;
                        if ui
                            .add(egui::Slider::new(&mut off, -0.2..=1.5).text("out").show_value(false))
                            .changed()
                        {
                            creature.attachments[i].offset = off;
                            creature.dirty = true;
                        }
                        if ui.button("x").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    creature.attachments.remove(i);
                    creature.dirty = true;
                }
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    io.0 = match super::persist::save(&creature) {
                        Ok(()) => format!("Saved to {}", super::persist::SAVE_PATH),
                        Err(e) => format!("Save failed: {e}"),
                    };
                }
                if ui.button("Load").clicked() {
                    match super::persist::load(&mut creature) {
                        Ok(()) => {
                            io.0 = format!("Loaded {}", super::persist::SAVE_PATH);
                            menu.target = None;
                        }
                        Err(e) => io.0 = format!("Load failed: {e}"),
                    }
                }
                if ui.button("Reset").clicked() {
                    *creature = Creature::default();
                    menu.target = None;
                    io.0.clear();
                }
            });
            if !io.0.is_empty() {
                ui.label(&io.0);
            }
        });

    // Right-click joint context menu.
    if let Some(target) = menu.target {
        let is_spine = target.part == PartId(0);
        egui::Window::new("joint_menu")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .fixed_pos(egui::pos2(menu.screen_pos.x, menu.screen_pos.y))
            .show(ctx, |ui| {
                if ui.button("Branch from here").clicked() {
                    creature.add_branch(target.part, target.joint, &symmetry);
                    menu.target = None;
                }
                ui.separator();
                ui.label("Attach:");
                for kind in AttachKind::ALL {
                    if ui.button(kind.label()).clicked() {
                        creature.add_attachment(kind, target.part, target.joint, &symmetry);
                        menu.target = None;
                    }
                }
                ui.separator();
                if ui.button("Insert node").clicked() {
                    creature.insert_node(target.part, target.joint);
                    menu.target = None;
                }
                let can_delete_node = creature
                    .part(target.part)
                    .map(|p| p.joints.len() > 2)
                    .unwrap_or(false);
                ui.add_enabled_ui(can_delete_node, |ui| {
                    if ui.button("Delete node").clicked() {
                        creature.delete_node(target.part, target.joint);
                        menu.target = None;
                    }
                });
                ui.separator();
                ui.add_enabled_ui(!is_spine, |ui| {
                    if ui.button("Delete limb").clicked() {
                        creature.delete_subtree(target.part);
                        menu.target = None;
                    }
                });
                if ui.button("Cancel").clicked() {
                    menu.target = None;
                }
            });
    }

    ui_wants.0 = ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui();
}
