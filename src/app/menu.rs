//! The menu bar.

use eframe::egui::{self, RichText};

use super::App;
use crate::entities::project::model::TrackKind;
use crate::features::export::ui::Dialog as ExportDialog;
use crate::shared::ui::theme;

impl App {
    pub(super) fn open_export(&mut self) {
        if self.project.duration() <= 0.0 {
            self.status = "내보낼 클립이 없습니다".into();
            return;
        }
        self.player.pause();
        if self.export.is_none() {
            self.export = Some(ExportDialog::new(&self.project, self.path.as_deref()));
        }
    }

    pub(super) fn menu_bar(&mut self, ui: &mut egui::Ui) {
        {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("파일", |ui| {
                    ui.set_min_width(220.0);
                    if ui.button("새 프로젝트   Ctrl+N").clicked() {
                        self.new_tab();
                        ui.close();
                    }
                    if ui.button("열기…   Ctrl+O").clicked() {
                        self.open_dialog_or(None);
                        ui.close();
                    }
                    if ui.button("이 탭 닫기   Ctrl+W").clicked() {
                        self.close_tab(self.cur);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("저장   Ctrl+S").clicked() {
                        self.save(false);
                        ui.close();
                    }
                    if ui.button("다른 이름으로 저장…   Ctrl+Shift+S").clicked() {
                        self.save(true);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("파일 가져오기…   Ctrl+I").clicked() {
                        self.import_dialog();
                        ui.close();
                    }
                    if ui.button("내보내기 (MP4)…   Ctrl+E").clicked() {
                        self.open_export();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("프로젝트 화면 설정").clicked() {
                        self.selected.clear();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("끝내기").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        ui.close();
                    }
                });
                ui.menu_button("편집", |ui| {
                    ui.set_min_width(220.0);
                    if ui.add_enabled(self.history.can_undo(&self.project), egui::Button::new("되돌리기   Ctrl+Z")).clicked() {
                        self.history.undo(&mut self.project);
                        ui.close();
                    }
                    if ui.add_enabled(self.history.can_redo(), egui::Button::new("다시 하기   Ctrl+Y")).clicked() {
                        self.history.redo(&mut self.project);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("재생 위치에서 자르기   S").clicked() {
                        self.split();
                        ui.close();
                    }
                    let none = self.selected.is_empty();
                    if ui.add_enabled(!none, egui::Button::new("지우기   Delete")).clicked() {
                        self.project.delete(&self.selected);
                        self.selected.clear();
                        ui.close();
                    }
                    if ui.add_enabled(!none, egui::Button::new("지우고 뒤 클립 당기기   Shift+Delete")).clicked() {
                        self.project.ripple_delete(&self.selected);
                        self.selected.clear();
                        ui.close();
                    }
                    if ui.add_enabled(self.selected.len() == 1, egui::Button::new("소리 분리")).clicked() {
                        if self.project.detach_audio(self.selected[0]).is_none() {
                            self.status = "분리할 소리가 없습니다".into();
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("비디오 트랙 추가").clicked() {
                        self.project.add_track(TrackKind::Video);
                        ui.close();
                    }
                    if ui.button("오디오 트랙 추가").clicked() {
                        self.project.add_track(TrackKind::Audio);
                        ui.close();
                    }
                    if ui.button("빈 트랙 모두 지우기").on_hover_text("클립이 없는 트랙을 지웁니다 (종류마다 하나는 남김)").clicked() {
                        let n = self.project.remove_empty_tracks();
                        self.status = if n == 0 { "지울 빈 트랙이 없습니다".into() } else { format!("빈 트랙 {n}개를 지웠습니다") };
                        ui.close();
                    }
                });
                ui.menu_button("도움말", |ui| {
                    ui.set_min_width(300.0);
                    for (k, what) in [
                        ("Space", "재생 / 멈춤"),
                        ("← →", "한 프레임 (Shift: 1초)"),
                        ("S, Ctrl+K", "재생 위치에서 자르기"),
                        ("Delete", "지우기 (Shift: 지우고 뒤 클립 당기기)"),
                        ("Ctrl+C / X / V", "복사 / 잘라내기 / 붙여넣기"),
                        ("Ctrl+N / Ctrl+W", "새 탭 / 탭 닫기"),
                        ("Ctrl+Tab", "다음 탭 (Shift: 이전)"),
                        ("Ctrl+휠, + −", "타임라인 확대 / 축소"),
                        ("휠", "타임라인 좌우로 움직이기"),
                        ("Alt+휠", "트랙 위아래로 움직이기"),
                        ("트랙 이름 오른쪽 클릭", "트랙 지우기·추가"),
                        ("미리보기에서 끌기", "고른 클립 옮기기 (모서리: 크기)"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(k).monospace().color(theme::ACCENT));
                            ui.label(what);
                        });
                    }
                    ui.separator();
                    ui.label(RichText::new(format!("뚝딱클립 {} · GPL-3.0 · 영상 처리: FFmpeg", env!("CARGO_PKG_VERSION"))).small().color(theme::TEXT_DIM));
                });
            });
        }
    }
}
