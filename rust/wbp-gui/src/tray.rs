//! The pup in the system tray (Java `Tray`, 2.34.0): closing the window can tuck it away by the clock, where it keeps
//! watching for bags. Double-click the icon to open it; right-click for Open, Pause or Start watching, Mute barks,
//! the overlay, and Quit. Windows only ("close.action" picks between the tray, quitting and asking).

/// What a click in the tray asked for.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    ToggleWatch,
    Mute,
    Overlay,
    Quit,
}

/// What the tray menu shows.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Look<'a> {
    pub name: &'a str,
    pub status: &'a str,
    pub watching: bool,
    pub muted: bool,
    pub overlay: bool,
}

#[cfg(windows)]
mod imp {
    use super::{Action, Look};
    use std::sync::mpsc::{channel, Receiver};
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    struct Items {
        status: MenuItem,
        open: MenuItem,
        watch: MenuItem,
        mute: CheckMenuItem,
        overlay: CheckMenuItem,
    }

    #[derive(Default)]
    pub struct Tray {
        icon: Option<TrayIcon>,
        items: Option<Items>,
        menu: Option<Menu>,
        rx: Option<Receiver<Action>>,
    }

    pub fn supported() -> bool {
        true
    }

    impl Tray {
        pub fn showing(&self) -> bool {
            self.icon.is_some()
        }

        /// Puts the pup in the tray (once); false if it couldn't.
        pub fn show(
            &mut self,
            ctx: &eframe::egui::Context,
            look: &Look,
            rgba: Vec<u8>,
            side: u32,
        ) -> bool {
            if self.icon.is_some() {
                self.refresh(look);
                return true;
            }
            if self.items.is_none() {
                let items = Items {
                    status: MenuItem::new(look.status, false, None),
                    open: MenuItem::new(format!("Open {}", look.name), true, None),
                    watch: MenuItem::new("Start watching", true, None),
                    mute: CheckMenuItem::new("Mute barks", true, look.muted, None),
                    overlay: CheckMenuItem::new("Show the overlay", true, look.overlay, None),
                };
                let quit = MenuItem::new("Quit", true, None);
                let ids = (
                    items.open.id().clone(),
                    items.watch.id().clone(),
                    items.mute.id().clone(),
                    items.overlay.id().clone(),
                    quit.id().clone(),
                );
                let (tx, rx) = channel();
                let (tx2, c1, c2) = (tx.clone(), ctx.clone(), ctx.clone());
                // the clicks go straight to the app, and wake it up even while its window is hidden
                MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                    let a = if e.id == ids.0 {
                        Action::Open
                    } else if e.id == ids.1 {
                        Action::ToggleWatch
                    } else if e.id == ids.2 {
                        Action::Mute
                    } else if e.id == ids.3 {
                        Action::Overlay
                    } else if e.id == ids.4 {
                        Action::Quit
                    } else {
                        return;
                    };
                    let _ = tx.send(a);
                    c1.request_repaint();
                })));
                TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                    let open = match e {
                        TrayIconEvent::DoubleClick {
                            button: MouseButton::Left,
                            ..
                        } => true,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } => true,
                        _ => false,
                    };
                    if open {
                        let _ = tx2.send(Action::Open);
                        c2.request_repaint();
                    }
                }));
                let menu = Menu::new();
                let sep = PredefinedMenuItem::separator();
                let sep2 = PredefinedMenuItem::separator();
                let ok = menu.append(&items.status).is_ok()
                    && menu.append(&sep).is_ok()
                    && menu.append(&items.open).is_ok()
                    && menu.append(&items.watch).is_ok()
                    && menu.append(&items.mute).is_ok()
                    && menu.append(&items.overlay).is_ok()
                    && menu.append(&sep2).is_ok()
                    && menu.append(&quit).is_ok();
                if !ok {
                    return false;
                }
                self.rx = Some(rx);
                self.items = Some(items);
                self.menu = Some(menu);
            }
            let Ok(icon) = Icon::from_rgba(rgba, side, side) else {
                return false;
            };
            let Some(menu) = self.menu.clone() else {
                return false;
            };
            match TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip(look.name)
                .with_icon(icon)
                .build()
            {
                Ok(t) => {
                    self.icon = Some(t);
                    self.refresh(look);
                    true
                }
                Err(_) => false,
            }
        }

        /// Takes the pup out of the tray.
        pub fn hide(&mut self) {
            self.icon = None;
        }

        /// The menu's words and ticks, up to date.
        pub fn refresh(&self, look: &Look) {
            let (Some(i), Some(items)) = (&self.icon, &self.items) else {
                return;
            };
            items.status.set_text(look.status);
            items.open.set_text(format!("Open {}", look.name));
            items.watch.set_text(if look.watching {
                "Pause watching"
            } else {
                "Start watching"
            });
            items.mute.set_checked(look.muted);
            items.overlay.set_checked(look.overlay);
            let _ = i.set_tooltip(Some(format!("{}: {}", look.name, look.status)));
        }

        /// The clicks since last time.
        pub fn poll(&self) -> Vec<Action> {
            self.rx
                .as_ref()
                .map(|r| r.try_iter().collect())
                .unwrap_or_default()
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Action, Look};

    /// No tray here: closing the window quits.
    #[derive(Default)]
    pub struct Tray;

    pub fn supported() -> bool {
        false
    }

    impl Tray {
        pub fn showing(&self) -> bool {
            false
        }
        pub fn show(
            &mut self,
            _ctx: &eframe::egui::Context,
            _look: &Look,
            _rgba: Vec<u8>,
            _side: u32,
        ) -> bool {
            false
        }
        pub fn hide(&mut self) {}
        pub fn refresh(&self, _look: &Look) {}
        pub fn poll(&self) -> Vec<Action> {
            Vec::new()
        }
    }
}

pub use imp::{supported, Tray};
