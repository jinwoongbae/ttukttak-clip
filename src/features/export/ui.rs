//! The 내보내기 window: where, how large, how good; then progress.

use std::path::PathBuf;

use eframe::egui::{self, RichText};

use super::model::{Encoder, Job, Settings, start};
use crate::entities::project::model::Project;
use crate::entities::render::mix::AudioMap;
use crate::shared::lib::timecode;
use crate::shared::ui::theme;

pub struct Dialog {
    pub out: PathBuf,
    /// Height of the output; width follows the project's shape.
    pub height: u32,
    pub quality: u8,
    pub encoder: Encoder,
    pub job: Option<Job>,
    pub message: Option<Result<String, String>>,
}

impl Dialog {
    pub fn new(p: &Project, project_path: Option<&std::path::Path>) -> Self {
        let out = project_path.map(|f| f.with_extension("mp4")).unwrap_or_else(|| {
            let dir = std::env::var("USERPROFILE").map(|h| PathBuf::from(h).join("Videos")).unwrap_or_default();
            dir.join("뚝딱클립.mp4")
        });
        Dialog { out, height: p.height, quality: 20, encoder: Encoder::Cpu, job: None, message: None }
    }

    /// Shows the window. Returns false once it is closed.
    pub fn show(&mut self, ctx: &egui::Context, p: &Project, audio: &AudioMap) -> bool {
        let mut open = true;
        let running = self.job.as_ref().is_some_and(|j| j.finished().is_none());
        egui::Window::new(RichText::new("내보내기").font(theme::title_font(16.0)))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.add_enabled_ui(!running, |ui| {
                    egui::Grid::new("export").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("파일");
                        ui.horizontal(|ui| {
                            let mut s = self.out.display().to_string();
                            if ui.add(egui::TextEdit::singleline(&mut s).desired_width(300.0)).changed() {
                                self.out = PathBuf::from(s);
                            }
                            if ui.button("찾아보기…").clicked()
                                && let Some(f) = rfd::FileDialog::new().add_filter("MP4 영상", &["mp4"]).set_file_name(self.out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).save_file()
                            {
                                self.out = f.with_extension("mp4");
                            }
                        });
                        ui.end_row();
                        ui.label("크기");
                        let aspect = p.width as f64 / p.height.max(1) as f64;
                        let size = |h: u32| (((h as f64 * aspect).round() as u32) & !1, h);
                        egui::ComboBox::from_id_salt("res")
                            .selected_text({
                                let (w, h) = size(self.height);
                                format!("{w} × {h}")
                            })
                            .show_ui(ui, |ui| {
                                let mut options = vec![p.height];
                                for h in [2160, 1440, 1080, 720, 480] {
                                    if h < p.height {
                                        options.push(h);
                                    }
                                }
                                for h in options {
                                    let (w, hh) = size(h);
                                    let tag = if h == p.height { " (프로젝트 크기)" } else { "" };
                                    ui.selectable_value(&mut self.height, h, format!("{w} × {hh}{tag}"));
                                }
                            });
                        ui.end_row();
                        ui.label("화질");
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.quality, 16, "아주 좋게");
                            ui.selectable_value(&mut self.quality, 20, "좋게");
                            ui.selectable_value(&mut self.quality, 24, "보통");
                            ui.selectable_value(&mut self.quality, 28, "작은 파일");
                        });
                        ui.end_row();
                        ui.label("만드는 장치");
                        egui::ComboBox::from_id_salt("enc").selected_text(self.encoder.label()).show_ui(ui, |ui| {
                            for e in Encoder::ALL {
                                ui.selectable_value(&mut self.encoder, e, e.label());
                            }
                        });
                        ui.end_row();
                    });
                    ui.label(RichText::new(format!("H.264 영상 + AAC 소리 (MP4) · 길이 {} · {}fps", timecode::short(p.duration()), (p.fps * 100.0).round() / 100.0)).small().color(theme::TEXT_DIM));
                });
                ui.add_space(8.0);
                if let Some(job) = &self.job {
                    let f = job.fraction();
                    let el = job.started.elapsed().as_secs_f64();
                    let left = if f > 0.02 { format!(" · 남은 시간 약 {}", timecode::short(el / f as f64 - el)) } else { String::new() };
                    ui.add(egui::ProgressBar::new(f).show_percentage().desired_width(ui.available_width()));
                    ui.label(RichText::new(format!("{} / {} 프레임{left}", job.done.load(std::sync::atomic::Ordering::Relaxed), job.total)).small());
                    match job.finished() {
                        Some(Ok(())) => {
                            self.message = Some(Ok(format!("다 만들었습니다: {} ({})", job.out.display(), timecode::short(el))));
                            self.job = None;
                        }
                        Some(Err(e)) => {
                            self.message = Some(Err(e));
                            self.job = None;
                        }
                        None => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                    }
                }
                match &self.message {
                    Some(Ok(m)) => {
                        ui.label(RichText::new(m).color(theme::ACCENT));
                        if ui.button("폴더 열기").clicked()
                            && let Some(dir) = self.out.parent()
                        {
                            let _ = std::process::Command::new("explorer").arg(dir).spawn();
                        }
                    }
                    Some(Err(e)) => {
                        ui.label(RichText::new(e).color(theme::WARN));
                    }
                    None => {}
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if running {
                        if ui.button("취소").clicked()
                            && let Some(j) = &self.job
                        {
                            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    } else {
                        let ready = p.duration() > 0.0 && !self.out.as_os_str().is_empty();
                        if ui.add_enabled(ready, egui::Button::new(RichText::new("  내보내기  ").strong()).fill(theme::ACCENT_DIM)).clicked() {
                            if self.out.extension().is_none() {
                                self.out.set_extension("mp4");
                            }
                            if let Some(dir) = self.out.parent() {
                                let _ = std::fs::create_dir_all(dir);
                            }
                            let (w, h) = (((self.height as f64 * p.width as f64 / p.height.max(1) as f64).round() as u32) & !1, self.height & !1);
                            self.message = None;
                            self.job = Some(start(p.clone(), audio.clone(), Settings { out: self.out.clone(), width: w, height: h, quality: self.quality, encoder: self.encoder }));
                        }
                    }
                });
            });
        if !open
            && let Some(j) = &self.job
        {
            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        open
    }
}
