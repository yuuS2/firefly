#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod download;

use std::path::PathBuf;

use download::{Event, Job};
use gpui::*;
use gpui_component::button::*;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::progress::Progress;
use gpui_component::*;

struct Baixador {
    url: Entity<InputState>,
    sel: [usize; 6],
    playlist: bool,
    folder: PathBuf,
    list: Option<PathBuf>,
    cookies: Option<PathBuf>,
    busy: bool,
    percent: f32,
    status: SharedString,
    _enter: Subscription,
}

const GROUPS: [(&str, &[&str]); 6] = [
    ("Baixar", &["Vídeo + áudio", "Só áudio", "Só vídeo", "Separados"]),
    ("Qualidade", &["Melhor", "4K", "1440p", "1080p", "720p", "480p"]),
    ("Codec de vídeo", &["Automático", "H.264", "VP9", "AV1"]),
    ("Formato do vídeo", &["MP4", "MKV", "WebM"]),
    ("Formato do áudio", &["MP3", "M4A", "Opus", "FLAC", "WAV", "Original"]),
    ("Qualidade do áudio", &["Melhor", "320k", "192k", "128k"]),
];

#[derive(Clone, Copy)]
enum Pick { Folder, List, Cookies }

fn chip(id: impl Into<ElementId>, label: &'static str, on: bool) -> Button {
    let button = Button::new(id).label(label);
    if on { button.primary() } else { button.ghost() }
}

impl Baixador {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let url = cx.new(|cx| InputState::new(window, cx).placeholder("Cole o link aqui"));
        let _enter = cx.subscribe_in(&url, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.start(cx);
            }
        });
        Self { url, sel: [0; 6], playlist: false, folder: download::folder(), list: None, cookies: None, busy: false,
            percent: 0.0, status: "".into(), _enter }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let url = self.url.read(cx).value().trim().to_string();
        if !url.starts_with("http") && (self.list.is_none() || !url.is_empty()) {
            self.status = "Cole um link que comece com http".into();
            cx.notify();
            return;
        }
        (self.busy, self.percent, self.status) = (true, 0.0, "Analisando o link…".into());
        let events = download::start(Job {
            url, sel: self.sel, playlist: self.playlist, folder: self.folder.clone(),
            list: self.list.clone(), cookies: self.cookies.clone(),
        });
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                let update = this.update(cx, |this, cx| {
                    match event {
                        Event::Progress(p, text) => (this.percent, this.status) = (p, text.into()),
                        Event::Done => (this.busy, this.percent, this.status) =
                            (false, 100.0, format!("Pronto! Salvo em {}", this.folder.display()).into()),
                        Event::Failed(e) => (this.busy, this.status) = (false, e.into()),
                    }
                    cx.notify();
                });
                if update.is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
}

impl Baixador {
    fn pick(&mut self, what: Pick, cx: &mut Context<Self>) {
        let folder = matches!(what, Pick::Folder);
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !folder, directories: folder, multiple: false, prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let result = paths.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(Ok(Some(found))) => if let Some(path) = found.into_iter().next() {
                        match what {
                            Pick::Folder => this.folder = path,
                            Pick::List => this.list = Some(path),
                            Pick::Cookies => this.cookies = Some(path),
                        }
                    },
                    Ok(Err(e)) => this.status = format!("Seletor de arquivos indisponível: {e}").into(),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn file_row(&self, what: Pick, label: &'static str, value: Option<&PathBuf>,
        cx: &mut Context<Self>) -> Div {
        let id = what as usize;
        let text = value.map_or("nenhum".to_string(), |p| p.display().to_string());
        h_flex().gap_2()
            .child(Button::new(("pick", id)).outline().label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.pick(what, cx))))
            .child(div().flex_1().overflow_hidden().text_sm().child(text))
            .children((value.is_some() && id > 0).then(|| {
                Button::new(("clear", id)).ghost().label("Limpar")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match what {
                            Pick::List => this.list = None,
                            _ => this.cookies = None,
                        }
                        cx.notify();
                    }))
            }))
    }
}

impl Render for Baixador {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (bg, fg, muted) = {
            let t = cx.theme();
            (t.background, t.foreground, t.muted_foreground)
        };
        let visible: &[usize] = match self.sel[0] {
            1 => &[0, 4, 5],
            3 => &[0, 1, 2],
            _ => &[0, 1, 2, 3],
        };
        let mut groups = Vec::new();
        for &g in visible {
            let (title, options) = GROUPS[g];
            let chips: Vec<_> = options.iter().enumerate().map(|(i, &label)| {
                chip((title, i), label, self.sel[g] == i).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.sel[g] = i;
                        cx.notify();
                    }))
            }).collect();
            groups.push(div().flex().flex_col().gap_1()
                .child(div().text_sm().text_color(muted).child(title))
                .child(h_flex().gap_2().flex_wrap().children(chips)));
        }
        let folder = self.file_row(Pick::Folder, "Pasta de destino", Some(&self.folder), cx);
        let list = self.file_row(Pick::List, "Lista de links (.txt)", self.list.as_ref(), cx);
        let cookies = self.file_row(Pick::Cookies, "Cookies (.txt)", self.cookies.as_ref(), cx);
        let playlist = if self.playlist { "✓ Baixar playlist inteira" } else { "Baixar playlist inteira" };

        div().id("main").overflow_y_scroll().size_full().flex().flex_col().gap_4().p_8().bg(bg).text_color(fg)
            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("O que vamos baixar?"))
            .child(h_flex().gap_2()
                .child(div().flex_1().child(Input::new(&self.url).large()))
                .child(Button::new("paste").large().label("Colar").on_click(cx.listener(
                    |this, _, window, cx| {
                        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            this.url.update(cx, |input, cx| {
                                input.set_value(text.trim().to_string(), window, cx)
                            });
                        }
                    }))))
            .children(groups)
            .child(folder)
            .child(list)
            .child(cookies)
            .child(h_flex().child(chip("playlist", playlist, false).outline().on_click(cx.listener(
                |this, _, _, cx| {
                    this.playlist = !this.playlist;
                    cx.notify();
                }))))
            .child(Button::new("go").primary().large().w_full()
                .label(if self.busy { "Baixando…" } else { "Baixar" })
                .loading(self.busy)
                .on_click(cx.listener(|this, _, _, cx| this.start(cx))))
            .child(Progress::new().value(self.percent))
            .child(h_flex().justify_between().gap_2()
                .child(div().flex_1().text_sm().text_color(muted).child(self.status.clone()))
                .child(Button::new("folder").ghost().label("Abrir pasta")
                    .on_click(cx.listener(|this, _, _, cx| cx.reveal_path(&this.folder)))))
    }
}

fn main() {
    Application::new().with_assets(gpui_component_assets::Assets).run(|cx: &mut App| {
        gpui_component::init(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(640.), px(780.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| Baixador::new(window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("não foi possível abrir a janela");
        cx.activate(true);
    });
}
