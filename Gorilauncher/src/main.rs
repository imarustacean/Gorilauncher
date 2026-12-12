mod gori_core;

use gori_core::config::{load_config, save_config, read_mod_file, download_mod, reconcile_installed_mods, Config, Mod};
use eframe::egui::{self, Ui};

use std::path::Path;
use std::process::Command;

use crate::gori_core::config::remove_mod;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions::default();

    eframe::run_native(
        "Gorilauncher",
        options,
        Box::new(|_cc| Ok(Box::new(Gorilauncher::default()))),
    )
}

struct Gorilauncher {
    selected_page: String,
    mods: Vec<Mod>,
    config: Config,
    current_error: Option<String>,
}

impl Default for Gorilauncher {
    fn default() -> Self {
        let mut startup_errors = Vec::new();

        let config_result = load_config();
        let config_loaded = config_result.is_ok();
        let mut config = config_result.unwrap_or_else(|error| {
            startup_errors.push(error);
            Config { game_dir: String::new(), load_mods: true, installed_mods: Vec::new() }
        });
        
        let mods = read_mod_file().unwrap_or_else(|error| {
            startup_errors.push(error);
            Vec::new()
        });

        if config_loaded && !config.game_dir.trim().is_empty() {
            if let Err(error) = reconcile_installed_mods(&mut config, &mods) {
                startup_errors.push(error);
            }
        }

        Self {
            selected_page: "Home".to_string(),
            mods,
            config,
            current_error: if startup_errors.is_empty() {
                None
            } else {
                Some(startup_errors.join("; "))
            },
        }
    }
}

impl eframe::App for Gorilauncher {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.ctx().set_visuals(egui::Visuals::dark());

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.selected_page, String::from("Home"), "Home");
                ui.selectable_value(&mut self.selected_page, String::from("Mods"), "Mods");
                ui.selectable_value(&mut self.selected_page, String::from("Settings"), "Settings");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.heading("Welcome to Gorilauncher")
                });
            });

            ui.separator();

            if let Some(err) = self.current_error.clone() {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgb(150, 35, 35))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .corner_radius(4.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(egui::Color32::WHITE, format!("⚠ {}", err));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("✖").clicked() {
                                    self.current_error = None;
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }

            ui.horizontal(|ui| {
                if self.selected_page == "Home" {
                    if ui.button("Launcher Gorilla Tag").clicked() {
                        let exe_path = Path::new(&self.config.game_dir).join("Gorilla Tag.exe");

                        match Command::new(&exe_path)
                            .current_dir(&self.config.game_dir)
                            .args(if !self.config.load_mods {
                                &["--doorstop-enabled", "false"][..]
                            } else {
                                &[]
                            })
                            .spawn()
                        {
                            Ok(_child) => self.current_error = None,
                            Err(e) => {
                                self.current_error = Some(format!("Failed To Launch Gorilla Tag at {:?}: {}", exe_path, e));
                            }
                        }
                    }

                    if ui.checkbox(&mut self.config.load_mods, "With Mods").changed() {
                        if let Err(error) = save_config(&self.config) {
                            self.current_error = Some(error);
                        } else {
                            self.current_error = None;
                        }
                    }
                } else if self.selected_page == "Mods" {
                    let mods = self.mods.clone();
                    egui::Grid::new("mods_grid")
                        .num_columns(3)
                        .spacing([10.0, 10.0])
                        .show(ui, |ui| {
                            for (i, mod_info) in mods.iter().enumerate() {
                                load_mod(ui, &mod_info.name, &mod_info.desc, self);

                                if (i + 1) % 3 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                } else if self.selected_page == "Settings" {
                    if ui.button("Save Gorilla Tag Directory").clicked() {
                        if let Err(error) = save_config(&self.config) {
                            self.current_error = Some(error);
                        } else {
                            self.current_error = None;
                        }
                    }

                    ui.add(
                        egui::TextEdit::singleline(&mut self.config.game_dir)
                            .desired_width(f32::INFINITY),
                    );
                }
            });
        });
    }
}

fn load_mod(ui: &mut Ui, name: &str, desc: &str, launcher: &mut Gorilauncher) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(200.0);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if launcher.config.installed_mods.contains(&name.to_string()) {
                        if ui.button(format!("Remove {name}")).clicked() {
                            match remove_mod(launcher, name) {
                                Ok(()) => launcher.current_error = None,
                                Err(error) => launcher.current_error = Some(error),
                            }
                        }
                    } else if ui.button("Install").clicked() {
                        match download_mod(launcher, name) {
                            Ok(()) => {
                                launcher.config.installed_mods.push(name.to_string());
                                match save_config(&launcher.config) {
                                    Ok(()) => launcher.current_error = None,
                                    Err(error) => {
                                        launcher.config.installed_mods.retain(|installed| installed != name);
                                        launcher.current_error = Some(error);
                                    }
                                }
                            }
                            Err(error) => launcher.current_error = Some(error),
                        }
                    }

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(name).size(16.0).strong())
                                .truncate(),
                        );
                    });
                });
            });
            ui.separator();
            ui.add(egui::Label::new(egui::RichText::new(desc).size(12.5)).wrap());
        });
    });
}
