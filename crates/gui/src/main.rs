mod app;

use app::{CleanerGui, scan};
use clear_core::config::Config;
use gpui_kit::{AppContext, WindowOptions};

fn main() {
    let config = Config::new();

    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        let window = gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
            cx.new(|_| CleanerGui::new(config.clone()))
        });

        if let Ok((_, entity)) = window {
            let task = cx.background_executor().spawn(async move {
                scan(&config).unwrap_or_else(|e| {
                    eprintln!("scan failed: {}", e);
                    Vec::new()
                })
            });
            cx.spawn(async move |cx| {
                let projects = task.await;
                entity.update(cx, |gui, cx| gui.set_projects(projects, cx));
            })
            .detach();
        } else if let Err(e) = window {
            eprintln!("failed to open window: {}", e);
        }
    });
}
