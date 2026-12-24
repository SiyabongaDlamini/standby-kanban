mod db;
mod icons;
mod render;
mod state;
mod theme;
mod window;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--render-previews" {
        window::render_previews(&args[2]);
        return;
    }
    if args.len() == 3 && args[1] == "--render-icon" {
        window::render_app_icon(&args[2]);
        return;
    }
    window::run_app();
}
