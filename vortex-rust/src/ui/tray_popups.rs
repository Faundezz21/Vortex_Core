// sincroniza la restauracion instantanea de la ventana principal desde los popups win32 pre-creados de tray.rs
use eframe::egui::{self, ViewportCommand};
use std::sync::{Arc, Mutex};

use crate::backend::tray::{attach_backend_to_tray, TrayEvents};
use crate::backend::{EngineState, VortexBackend};

#[derive(Default)]
pub struct TrayUiState {
    pub attached: bool,
}

pub fn handle_tray_and_popups(
    ctx: &egui::Context,
    backend: &VortexBackend,
    _st: &EngineState,
    events: &Arc<Mutex<TrayEvents>>,
    ui_state: &mut TrayUiState,
    main_hidden: &mut bool,
) {
    if !ui_state.attached {
        attach_backend_to_tray(backend.clone());
        ui_state.attached = true;
    }
    if let Ok(mut ev) = events.lock()
        && ev.restore_main
    {
        ev.restore_main = false;
        *main_hidden = false;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
    }
}
