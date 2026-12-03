//! Menüleiste (Ein/Aus-Schalter) und globale Tastenkürzel.

use crate::core::{self, LogKind, SharedRef};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::Arc;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

pub struct Tray {
    _icon: TrayIcon,
    status: MenuItem,
    toggle: CheckMenuItem,
    last: (bool, String),
}

pub struct Hotkeys {
    _mgr: GlobalHotKeyManager,
}

impl Tray {
    pub fn new(shared: SharedRef) -> Option<Tray> {
        let menu = Menu::new();
        let status = MenuItem::new("Tarnkappe", false, None);
        let on = shared.lock().ok()?.settings.protection_on;
        let toggle = CheckMenuItem::new("Schutz aktiv", true, on, None);
        let mask_now = MenuItem::new("Zwischenablage jetzt anonymisieren", true, None);
        let restore_now = MenuItem::new("Originale in die Zwischenablage", true, None);
        let hint = MenuItem::new("⌃⌥⌘V Original einfügen · ⌃⌥⌘A Anonymisiert einfügen", false, None);
        let open = MenuItem::new("Fenster öffnen …", true, None);
        let forget = MenuItem::new("Alle Zuordnungen vergessen", true, None);
        let quit = MenuItem::new("Tarnkappe beenden", true, None);
        menu.append(&status).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&toggle).ok()?;
        menu.append(&mask_now).ok()?;
        menu.append(&restore_now).ok()?;
        menu.append(&hint).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&open).ok()?;
        menu.append(&forget).ok()?;
        menu.append(&PredefinedMenuItem::separator()).ok()?;
        menu.append(&quit).ok()?;

        let rgba = crate::icon::template_icon(44);
        let icon = tray_icon::Icon::from_rgba(rgba, 44, 44).ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_icon_templated(icon)
            .with_tooltip("Tarnkappe – Datenschutz für KI-Chats")
            .build()
            .ok()?;

        let ids = (
            toggle.id().clone(),
            mask_now.id().clone(),
            restore_now.id().clone(),
            open.id().clone(),
            forget.id().clone(),
            quit.id().clone(),
        );
        let sh = shared.clone();
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let Ok(mut s) = sh.lock() else { return };
            if e.id == ids.0 {
                s.settings.protection_on = !s.settings.protection_on;
                let on = s.settings.protection_on;
                s.log(LogKind::Info, if on { "Schutz eingeschaltet (Menüleiste)" } else { "Schutz pausiert (Menüleiste)" });
                if !on {
                    // Beim Ausschalten Originale zurücklegen
                    core::enforce(&mut s, core::Zone::Normal);
                }
            } else if e.id == ids.1 {
                core::manual_mask_clipboard(&mut s);
            } else if e.id == ids.2 {
                core::manual_restore_clipboard(&mut s);
            } else if e.id == ids.3 {
                s.show_window = true;
                s.repaint();
            } else if e.id == ids.4 {
                s.vault.clear();
                s.log(LogKind::Info, "Alle Zuordnungen vergessen");
            } else if e.id == ids.5 {
                // Originale zurücklegen, dann beenden
                core::enforce(&mut s, core::Zone::Normal);
                s.quit = true;
                s.repaint();
                drop(s);
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    std::process::exit(0);
                });
            }
        })));

        Some(Tray { _icon: tray, status, toggle, last: (on, String::new()) })
    }

    /// Menüeinträge mit dem aktuellen Zustand abgleichen.
    pub fn sync(&mut self, on: bool, status: String) {
        if self.last.0 != on {
            self.toggle.set_checked(on);
        }
        if self.last.1 != status {
            self.status.set_text(&status);
        }
        self.toggle.set_checked(on);
        self.last = (on, status);
    }
}

impl Hotkeys {
    pub fn new(shared: SharedRef) -> Option<Hotkeys> {
        let mgr = GlobalHotKeyManager::new().ok()?;
        let mods = Modifiers::CONTROL | Modifiers::ALT | Modifiers::META;
        let orig = HotKey::new(Some(mods), Code::KeyV);
        let anon = HotKey::new(Some(mods), Code::KeyA);
        let ok = mgr.register(orig).is_ok() & mgr.register(anon).is_ok();
        if !ok {
            if let Ok(mut sh) = shared.lock() {
                sh.log(core::LogKind::Warn, "Tastenkürzel ⌃⌥⌘V / ⌃⌥⌘A sind schon von einer anderen App belegt");
            }
        }
        let (id_o, id_a) = (orig.id(), anon.id());
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state != HotKeyState::Pressed {
                return;
            }
            let enabled = shared.lock().map(|s| s.settings.hotkeys).unwrap_or(false);
            if !enabled {
                return;
            }
            if e.id == id_o {
                core::paste_variant(shared.clone(), true);
            } else if e.id == id_a {
                core::paste_variant(shared.clone(), false);
            }
        }));
        Some(Hotkeys { _mgr: mgr })
    }
}
