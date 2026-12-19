//! The tool ribbon under the menu, grouped like 뚝딱문서's and 뚝딱캐드's.

use eframe::egui;

use super::App;
use crate::entities::project::model::TrackKind;
use crate::features::titles;
use crate::shared::ui::controls::{group, tool_button};
use crate::shared::ui::icons::Icon;
use crate::widgets::library::Tab;

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 4.0);
            ui.add_space(4.0);
            group(ui, "파일", |ui| {
                if tool_button(ui, Icon::New, "새로", "새 프로젝트 (Ctrl+N)").clicked() {
                    self.new_tab();
                }
                if tool_button(ui, Icon::Open, "열기", "프로젝트 열기 (Ctrl+O)").clicked() {
                    self.open_dialog_or(None);
                }
                if tool_button(ui, Icon::Save, "저장", "저장 (Ctrl+S)").clicked() {
                    self.save(false);
                }
                if tool_button(ui, Icon::Import, "가져오기", "영상·소리·그림 가져오기 (Ctrl+I)").clicked() {
                    self.import_dialog();
                }
                if tool_button(ui, Icon::Export, "내보내기", "MP4 영상으로 만들기 (Ctrl+E)").clicked() {
                    self.open_export();
                }
            });
            group(ui, "편집", |ui| {
                if tool_button(ui, Icon::Undo, "되돌리기", "되돌리기 (Ctrl+Z)").clicked() {
                    self.history.undo(&mut self.project);
                }
                if tool_button(ui, Icon::Redo, "다시", "다시 하기 (Ctrl+Y)").clicked() {
                    self.history.redo(&mut self.project);
                }
                if tool_button(ui, Icon::Cut, "자르기", "재생 위치에서 자르기 (S)\n클립을 골랐으면 그 클립만").clicked() {
                    self.split();
                }
                if tool_button(ui, Icon::Delete, "지우기", "고른 클립 지우기 (Delete)").clicked() {
                    self.project.delete(&self.selected);
                    self.selected.clear();
                }
                if tool_button(ui, Icon::Ripple, "빈틈 메우기", "영상 사이 빈 공간이 있으면 당겨줍니다\n자막·소리 등 다른 트랙도 함께 당겨 맞춥니다\n기준: 고른 클립의 트랙, 없으면 맨 아래 비디오 트랙 (V1)").clicked() {
                    self.close_gaps();
                }
                if tool_button(ui, Icon::Detach, "소리 분리", "영상의 소리를 오디오 트랙으로 옮기기").clicked() {
                    let done = self.selected.first().and_then(|&id| self.project.detach_audio(id));
                    if done.is_none() {
                        self.status = "소리를 분리할 영상 클립을 고르세요".into();
                    }
                }
            });
            group(ui, "넣기", |ui| {
                if tool_button(ui, Icon::Text, "글자", "재생 위치에 제목 넣기 (모양은 왼쪽 '글자'에서 고릅니다)").clicked() {
                    let st = titles::model::presets(self.project.width as f32, self.project.height as f32).remove(0).1;
                    self.selected = vec![titles::model::add_title(&mut self.project, st, self.playhead)];
                    self.tab = Tab::Text;
                }
                if tool_button(ui, Icon::Solid, "색 화면", "재생 위치에 검은 화면 넣기").clicked() {
                    self.selected = vec![titles::model::add_solid(&mut self.project, [0, 0, 0, 255], self.playhead)];
                }
                if tool_button(ui, Icon::Transition, "전환", "고른 클립 앞에 넣을 전환 고르기").clicked() {
                    self.tab = Tab::Transitions;
                }
                if tool_button(ui, Icon::VideoTrack, "비디오 트랙", "비디오 트랙 추가 (맨 위에)").clicked() {
                    self.project.add_track(TrackKind::Video);
                }
                if tool_button(ui, Icon::AudioTrack, "오디오 트랙", "오디오 트랙 추가").clicked() {
                    self.project.add_track(TrackKind::Audio);
                }
            });
            group(ui, "프로젝트", |ui| {
                if tool_button(ui, Icon::Settings, "화면 설정", "화면 모양·화질·초당 프레임·배경색\n(오른쪽 패널에 보입니다)").clicked() {
                    self.selected.clear();
                }
            });
        });
    }
}
