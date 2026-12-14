#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cache;
mod config;
mod decoder;
mod directory;
mod platform;
mod renderer;
mod updater;
mod viewport;

use std::path::PathBuf;
use winit::event_loop::EventLoop;

use app::{App, AppEvent};

fn main() {
    let initial_path: Option<PathBuf> = std::env::args_os().nth(1).map(PathBuf::from);

    let event_loop = EventLoop::<AppEvent>::with_user_event()
        .build()
        .expect("Failed to create winit event loop");

    let proxy = event_loop.create_proxy();
    let mut app = App::new(initial_path, proxy);

    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("Event loop error: {err}");
    }
}
