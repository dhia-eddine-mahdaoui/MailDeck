use super::*;
use serde_json::{Value, json};
use std::fs;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prefs {
    pub dark: bool,
    pub left: bool,
    pub inspector: bool,
    pub dock: bool,
    pub sync: bool,
    pub night: bool,
    pub mask: u8,
    pub cols: usize,
    pub zoom: f32,
    pub left_w: f32,
    pub right_w: f32,
    pub dock_h: f32,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            dark: true,
            left: true,
            inspector: true,
            dock: false,
            sync: true,
            night: false,
            mask: 6,
            cols: 0,
            zoom: 0.,
            left_w: 210.,
            right_w: 310.,
            dock_h: 220.,
        }
    }
}

impl Prefs {
    fn path() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|root| root.is_absolute())
            .map(|root| root.join("MailDeck").join("preferences.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|path| fs::File::open(path).ok())
            .and_then(|file| serde_json::from_reader(file.take(16384)).ok())
            .map(Self::decode)
            .unwrap_or_default()
    }

    fn decode(v: Value) -> Self {
        let d = Self::default();
        let flag = |k: &str, default| v[k].as_bool().unwrap_or(default);
        let number = |k: &str, default: f32, lo: f32, hi: f32| {
            v[k].as_f64()
                .map(|n| n as f32)
                .filter(|n| (lo..=hi).contains(n))
                .unwrap_or(default)
        };
        Self {
            dark: flag("dark", d.dark),
            left: flag("left", d.left),
            inspector: flag("inspector", d.inspector),
            dock: flag("dock", d.dock),
            sync: flag("sync", d.sync),
            night: flag("night", d.night),
            mask: v["capture_mask"]
                .as_u64()
                .filter(|m| (1..64).contains(m))
                .map_or(d.mask, |m| m as u8),
            cols: v["cols"]
                .as_u64()
                .filter(|c| *c <= 3)
                .map_or(d.cols, |c| c as usize),
            zoom: number("zoom", 0., 0.25, 3.),
            left_w: number("left_w", d.left_w, 80., 2048.),
            right_w: number("right_w", d.right_w, 80., 2048.),
            dock_h: number("dock_h", d.dock_h, 60., 2048.),
        }
    }

    fn encode(&self) -> Value {
        json!({
            "dark":self.dark, "left":self.left, "inspector":self.inspector, "dock":self.dock,
            "sync":self.sync, "night":self.night, "capture_mask":self.mask, "cols":self.cols,
            "zoom":self.zoom, "left_w":self.left_w, "right_w":self.right_w, "dock_h":self.dock_h,
        })
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(dir) = path.parent()
            && fs::create_dir_all(dir).is_ok()
        {
            let _ = fs::write(path, self.encode().to_string());
        }
    }
}

const CATEGORIES: [&str; 7] = [
    "Appearance",
    "Rendering",
    "Privacy & Security",
    "Clients & Devices",
    "Comparison",
    "Storage",
    "Keyboard Shortcuts",
];

impl App {
    pub(super) fn client_choices(&mut self, ui: &mut Ui) {
        for i in ORDER {
            let bit = 1u8 << i;
            let mut selected = self.prefs.mask & bit != 0;
            if ui
                .add_enabled(
                    self.prefs.mask != bit,
                    Checkbox::new(&mut selected, PROFILES[i].0),
                )
                .on_hover_text(if i <= 2 {
                    "Capture a window or attach an image"
                } else {
                    "Attach a device screenshot"
                })
                .on_disabled_hover_text("Keep at least one client selected")
                .changed()
            {
                self.prefs.mask ^= bit;
            }
        }
        if self.client >= PROFILES.len() || self.prefs.mask & (1 << self.client) == 0 {
            self.client = ORDER
                .into_iter()
                .find(|i| self.prefs.mask & (1 << i) != 0)
                .unwrap_or(2);
        }
    }

    pub(super) fn settings_ui(&mut self, ctx: &Context) {
        let Some(mut category) = self.settings else {
            return;
        };
        category = category.min(CATEGORIES.len() - 1);
        let mut open = true;
        Window::new("Settings").open(&mut open).collapsible(false).default_width(538.).resizable(false).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(156.);
                    for (index, title) in CATEGORIES.iter().enumerate() {
                        ui.selectable_value(&mut category, index, *title);
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.set_width(344.);
                    ui.set_min_height(250.);
                    ui.label(strong(CATEGORIES[category]));
                    ui.add_space(6.);
                    match category {
                        0 => {
                            ui.horizontal(|ui| {
                                ui.label("Theme");
                                ui.selectable_value(&mut self.prefs.dark, false, "Light");
                                ui.selectable_value(&mut self.prefs.dark, true, "Dark");
                            });
                            ui.separator();
                            ui.checkbox(&mut self.prefs.left, "Explorer");
                            ui.checkbox(&mut self.prefs.inspector, "Inspector");
                            ui.checkbox(&mut self.prefs.dock, "Issues panel");
                        }
                        1 => {
                            ui.checkbox(&mut self.prefs.night, "Dark source layout");
                            small(ui, "Client panes only display captured pixels. Dark mode here applies to Source layout.");
                            ui.add_space(10.);
                            ui.label("Preview zoom");
                            ui.horizontal_wrapped(|ui| {
                                for (z, name) in [(0., "Fit"), (0.5, "50%"), (0.75, "75%"), (1., "100%"), (1.5, "150%"), (2., "200%")] {
                                    ui.selectable_value(&mut self.prefs.zoom, z, name);
                                }
                            });
                        }
                        2 => {
                            ui.label("Remote images are blocked until you enable Show images for a newsletter.");
                            ui.label("The optional temporary inbox contacts Mail.tm only after you create an address. It never uploads local documents.");
                            small(ui, "MailDeck reads messages and screenshots locally. Scripts stay disabled. Image hosts may record requests when Show images is on.");
                            ui.add_space(10.);
                            ui.label("Recent files");
                            small(ui, "File paths stay in memory until you close MailDeck. Clearing this list keeps your files and open messages.");
                            if ui.add_enabled(!self.recent.is_empty(), Button::new("Clear recent files")).clicked() {
                                self.recent.clear();
                            }
                        }
                        3 => {
                            self.client_choices(ui);
                            ui.separator();
                            ui.label("Preview layout");
                            ui.horizontal_wrapped(|ui| {
                                for (n, name) in ["Side by side", "Single", "2 columns", "3 columns"].into_iter().enumerate() {
                                    ui.selectable_value(&mut self.prefs.cols, n, name);
                                }
                            });
                        }
                        4 => {
                            ui.checkbox(&mut self.prefs.sync, "Synchronize scrolling");
                            small(ui, "For screenshot overlays, use identical image dimensions and matching capture details. Check alignment before judging pixel differences.");
                        }
                        5 => {
                            ui.label("Local preferences");
                            small(ui, "Only appearance, panel sizes, preview and comparison options are stored here.");
                            if let Some(path) = Prefs::path() {
                                ui.add(Label::new(path.display().to_string()).wrap().selectable(true));
                            } else {
                                ui.label("Local storage unavailable. Settings apply to this session only.");
                            }
                            ui.add_space(10.);
                            if ui.button("Restore default settings").clicked() {
                                self.prefs = Prefs::default();
                                self.client = 2;
                            }
                        }
                        _ => {
                            Grid::new("settings_shortcuts").spacing([20., 5.]).show(ui, |ui| {
                                for (key, action) in [
                                    ("Ctrl + M", "Temporary inbox"),
                                    ("Ctrl + O", "Import message A"),
                                    ("Ctrl + E", "Export report"),
                                    ("Ctrl + F", "Search source"),
                                    ("Ctrl + R", "Recheck"),
                                    ("F6", "Cycle views"),
                                    ("F11", "Toggle fullscreen"),
                                    ("Ctrl + B", "Toggle Explorer"),
                                    ("Ctrl + I", "Toggle Inspector"),
                                    ("Ctrl + J", "Toggle issues"),
                                ] {
                                    ui.monospace(key);
                                    ui.label(action);
                                    ui.end_row();
                                }
                            });
                        }
                    }
                });
            });
        });
        self.settings = open.then_some(category);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_preferences_fall_back_individually() {
        for mask in [0, 64, 257] {
            let p = Prefs::decode(
                json!({"dark":false,"capture_mask":mask,"cols":4,"zoom":0.01,"left_w":-5}),
            );
            assert_eq!(
                p,
                Prefs {
                    dark: false,
                    ..Prefs::default()
                }
            );
        }
    }

    #[test]
    fn preferences_round_trip() {
        let p = Prefs {
            dark: false,
            left: false,
            inspector: false,
            dock: true,
            sync: false,
            night: true,
            mask: 32,
            cols: 3,
            zoom: 1.25,
            left_w: 240.,
            right_w: 355.,
            dock_h: 180.,
        };
        assert_eq!(Prefs::decode(p.encode()), p);
        assert_eq!(Prefs::decode(Prefs::default().encode()), Prefs::default());
    }
}
