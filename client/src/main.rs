#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod game;
mod net;
mod runtime;

use std::sync::mpsc::{self, Receiver, Sender};

use api::Session;
use eframe::egui;
use net::{NetEvent, Player};

const SERVER_URL: &str = match option_env!("CTR_SERVER_URL") {
    Some(value) => value,
    None => "http://127.0.0.1:8787",
};

enum UiEvent {
    Session(Result<Session, String>),
    Network(NetEvent),
}

struct CtrOnlineApp {
    nickname: String,
    room_code: String,
    session: Option<Session>,
    players: Vec<Player>,
    status: String,
    busy: bool,
    game_started: bool,
    tx: Sender<UiEvent>,
    rx: Receiver<UiEvent>,
}

impl Default for CtrOnlineApp {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            nickname: String::new(),
            room_code: String::new(),
            session: None,
            players: Vec::new(),
            status: "Escribe tu nickname para empezar".into(),
            busy: false,
            game_started: false,
            tx,
            rx,
        }
    }
}

impl CtrOnlineApp {
    fn create_room(&mut self) {
        if !valid_nickname(&self.nickname) {
            self.status = "Usa entre 2 y 16 letras, números, _ o -".into();
            return;
        }
        self.busy = true;
        self.status = "Creando sala…".into();
        let nickname = self.nickname.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = api::create_room(SERVER_URL, &nickname).map_err(|error| error.0);
            let _ = tx.send(UiEvent::Session(result));
        });
    }

    fn join_room(&mut self) {
        if !valid_nickname(&self.nickname) || self.room_code.trim().len() != 8 {
            self.status = "Revisa el nickname y el código de 8 caracteres".into();
            return;
        }
        self.busy = true;
        self.status = "Entrando a la sala…".into();
        let nickname = self.nickname.clone();
        let room_code = self.room_code.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = api::join_room(SERVER_URL, &room_code, &nickname).map_err(|error| error.0);
            let _ = tx.send(UiEvent::Session(result));
        });
    }

    fn connect(&mut self, session: Session) {
        self.room_code.clone_from(&session.room_code);
        self.status = format!("Conectando a {}…", session.room_code);
        self.session = Some(session.clone());
        let (net_tx, net_rx) = mpsc::channel();
        net::connect(SERVER_URL.into(), session, net_tx);
        let ui_tx = self.tx.clone();
        std::thread::spawn(move || {
            while let Ok(event) = net_rx.recv() {
                if ui_tx.send(UiEvent::Network(event)).is_err() {
                    break;
                }
            }
        });
    }

    fn poll_events(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                UiEvent::Session(Ok(session)) => self.connect(session),
                UiEvent::Session(Err(error)) => {
                    self.busy = false;
                    self.status = translate_error(&error).into();
                }
                UiEvent::Network(NetEvent::Connected(players)) => {
                    self.busy = false;
                    self.players = players;
                    self.status = "Sala lista; esperando jugadores".into();
                }
                UiEvent::Network(NetEvent::PlayerConnected(player)) => {
                    self.players.retain(|current| current.slot != player.slot);
                    self.players.push(player);
                    self.players.sort_by_key(|current| current.slot);
                    self.status = "Jugador conectado".into();
                }
                UiEvent::Network(NetEvent::PlayerDisconnected(slot)) => {
                    self.players.retain(|player| player.slot != slot);
                    self.status = "Jugador desconectado; puede reconectarse".into();
                }
                UiEvent::Network(NetEvent::Desync(frame)) => {
                    self.status = format!("Corrigiendo desincronización en frame {frame}");
                }
                UiEvent::Network(NetEvent::Error(error)) => {
                    self.busy = false;
                    self.status = error;
                }
            }
            self.maybe_start_game();
        }
    }

    fn maybe_start_game(&mut self) {
        if self.game_started || self.players.len() < 2 {
            return;
        }
        let Some(session) = self.session.as_ref() else {
            return;
        };
        match game::launch(session) {
            Ok(()) => {
                self.game_started = true;
                self.status = "CTR iniciado; netcode Cloudflare activo".into();
            }
            Err(error) => self.status = error,
        }
    }
}

impl eframe::App for CtrOnlineApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events();
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.heading("CTR ONLINE");
                ui.label("60 FPS · netcode GGPO · 2 jugadores");
                ui.add_space(24.0);
            });

            if let Some(session) = &self.session {
                ui.group(|ui| {
                    ui.heading(format!("Sala {}", session.room_code));
                    ui.label(format!(
                        "{} · jugador {}",
                        session.nickname,
                        session.slot + 1
                    ));
                    ui.separator();
                    for player in &self.players {
                        ui.label(format!("{}. {}", player.slot + 1, player.nickname));
                    }
                });
            } else {
                ui.label("Nickname");
                ui.text_edit_singleline(&mut self.nickname);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!self.busy, egui::Button::new("Crear partida"))
                        .clicked()
                    {
                        self.create_room();
                    }
                    ui.separator();
                    ui.label("Código");
                    ui.add(egui::TextEdit::singleline(&mut self.room_code).desired_width(100.0));
                    if ui
                        .add_enabled(!self.busy, egui::Button::new("Unirse"))
                        .clicked()
                    {
                        self.join_room();
                    }
                });
            }

            ui.add_space(18.0);
            ui.separator();
            ui.label(&self.status);
        });
    }
}

fn valid_nickname(value: &str) -> bool {
    let length = value.chars().count();
    (2..=16).contains(&length)
        && value
            .chars()
            .all(|character| character.is_alphanumeric() || character == '_' || character == '-')
}

fn translate_error(error: &str) -> &str {
    match error {
        "room_not_found" => "La sala no existe",
        "room_full" => "La sala está llena",
        "nickname_taken" => "Ese nickname ya está en uso",
        "invalid_nickname" => "Nickname inválido",
        _ => error,
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([520.0, 360.0])
            .with_min_inner_size([460.0, 320.0])
            .with_title("CTR Online"),
        ..Default::default()
    };
    eframe::run_native(
        "CTR Online",
        options,
        Box::new(|_| {
            let mut app = CtrOnlineApp::default();
            if let Ok(json) = std::env::var("CTR_SESSION_JSON") {
                if let Ok(session) = serde_json::from_str::<Session>(&json) {
                    app.nickname.clone_from(&session.nickname);
                    app.connect(session);
                }
            }
            Ok(Box::new(app))
        }),
    )
}
