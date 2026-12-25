mod config;
mod download;
mod events;
mod game_args;
mod launcher;
mod microsoft_auth;
mod mojang;
mod natives;
mod os;

fn main() -> Result<(), String> {
    launcher::run()
}
