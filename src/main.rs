mod store;
use gpui::{prelude::*, *};
use std::{path::PathBuf, sync::mpsc, time::Duration};
use store::Snapshot;

struct Desktop {
    data: Snapshot,
    requests: mpsc::Sender<String>,
    status: String,
    active_only: bool,
    scroll: ScrollHandle,
}
fn path() -> PathBuf {
    std::env::var_os("FALALA_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                .join(".t3/userdata/statev2.sqlite")
        })
}
impl Desktop {
    fn new(cx: &mut Context<Self>) -> Self {
        let (requests, rx) = mpsc::channel();
        let (tx, updates) = mpsc::channel();
        std::thread::spawn(move || store::run(&path(), rx, tx));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                let latest = updates.try_iter().last();
                if this
                    .update(cx, |app, cx| {
                        if let Some(result) = latest {
                            match result {
                                Ok(data) => {
                                    if app.data.selected != data.selected {
                                        app.scroll.scroll_to_bottom();
                                    }
                                    if data == app.data && app.status == "Local · Read only" {
                                        return;
                                    }
                                    app.status = "Local · Read only".into();
                                    app.data = data;
                                }
                                Err(_) => {
                                    app.status = "Cannot read workspace · Check FALALA_DB".into()
                                }
                            }
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            data: Snapshot::default(),
            requests,
            status: "Connecting…".into(),
            active_only: false,
            scroll: ScrollHandle::new(),
        }
    }
}
impl Render for Desktop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mint = rgb(0x98d9bc);
        let dim = rgb(0xa0a9b6);
        let gold = rgb(0xffbe88);
        let mut rail = div().id("threads").flex_1().overflow_y_scroll().px_3();
        let mut count = 0;
        for t in &self.data.threads {
            if self.active_only && t.state == "Recent" {
                continue;
            }
            count += 1;
            let id = t.id.clone();
            let selected = self.data.selected == id;
            rail = rail.child(
                div()
                    .id(SharedString::from(id.clone()))
                    .cursor_pointer()
                    .rounded_lg()
                    .p_3()
                    .mb_1()
                    .bg(rgb(if selected { 0x30443f } else { 0x191d24 }))
                    .hover(|s| s.bg(rgb(0x29343a)))
                    .child(div().truncate().text_sm().child(t.title.clone()))
                    .child(
                        div()
                            .mt_1()
                            .text_xs()
                            .text_color(match t.state.as_str() {
                                "Working" => mint,
                                "Needs input" | "Failed" => gold,
                                _ => dim,
                            })
                            .truncate()
                            .child(format!("{}   /   {}", t.state, t.project)),
                    )
                    .on_click(cx.listener(move |app, _, _, _| {
                        let _ = app.requests.send(id.clone());
                    })),
            );
        }
        if count == 0 {
            rail = rail.child(
                div()
                    .p_3()
                    .text_sm()
                    .text_color(dim)
                    .child("No matching conversations"),
            )
        }
        let mut log = div()
            .id("log")
            .track_scroll(&self.scroll)
            .flex_1()
            .overflow_y_scroll()
            .px_8()
            .py_5();
        for (role, text) in &self.data.messages {
            let mine = role == "user";
            log = log.child(
                div()
                    .mb_6()
                    .child(
                        div()
                            .text_xs()
                            .mb_2()
                            .text_color(if mine { gold } else { mint })
                            .child(if mine {
                                "YOU".to_string()
                            } else {
                                role.to_uppercase()
                            }),
                    )
                    .child(div().text_base().line_height(px(24.)).child(text.clone())),
            );
        }
        let title = self
            .data
            .threads
            .iter()
            .find(|t| t.id == self.data.selected)
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Conversations".into());
        div().size_full().flex().bg(rgb(0x11151b)).text_color(rgb(0xe5e8e9))
 .child(div().w(px(295.)).flex_none().flex().flex_col().bg(rgb(0x191d24))
 .child(div().p_5().text_xl().text_color(mint).child("✳  Falala"))
 .child(div().id("filter").cursor_pointer().px_5().pb_4().text_sm().text_color(gold).child(if self.active_only{"Active only   ·   Show all"}else{"All threads   ·   Show active"}).on_click(cx.listener(|app,_,_,cx|{app.active_only = !app.active_only;cx.notify()})))
 .child(rail).child(div().p_4().text_xs().text_color(dim).child(format!("{} conversations",count))))
 .child(div().flex().flex_col().flex_1().min_w_0()
 .child(div().px_8().py_5().border_b_1().border_color(rgb(0x2b303a)).truncate().child(title))
 .child(log)
 .child(div().px_6().py_3().bg(rgb(0x1c232b)).text_xs().text_color(mint).child(format!("{}     /     {} messages     /     Unofficial · Independent project",self.status,self.data.messages.len()))))
    }
}
fn main() {
    if std::env::args().any(|a| a == "--check") {
        let (_send, rx) = mpsc::channel();
        let (tx, results) = mpsc::channel();
        std::thread::spawn(move || store::run(&path(), rx, tx));
        let data = results.recv().unwrap().unwrap();
        println!(
            "{} threads, {} messages",
            data.threads.len(),
            data.messages.len()
        );
        return;
    }
    gpui_platform::application().run(|cx| {
        let bounds = Bounds::centered(None, size(px(1120.), px(760.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Falala");
                cx.new(Desktop::new)
            },
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}
