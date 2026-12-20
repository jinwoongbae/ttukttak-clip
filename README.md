> **이 저장소는 보관되었습니다.** 뚝딱클립는 이제 [jinwoongbae/ttukttak](https://github.com/jinwoongbae/ttukttak/tree/main/apps/clip)의 `apps/clip`에서 개발합니다.
> 지금까지의 커밋 기록은 모두 그쪽으로 옮겨 갔습니다. 예전 릴리스는 이 저장소에 그대로 있고, 새 릴리스는 새 저장소에 `clip-v…` 태그로 올라갑니다.

# 뚝딱클립 (TtukttakClip)

무료 멀티트랙 영상 편집기. Rust + egui, 영상·소리 읽기와 쓰기는 FFmpeg.

목표: 돈 들이지 않고 프리미어처럼 여러 트랙을 겹쳐 편집하고, 한글 자막이 깨지지 않는 MP4를 만드는 프로그램.

## 실행

```
powershell -ExecutionPolicy Bypass -File scripts\fetch_ffmpeg.ps1   # 처음 한 번: FFmpeg 받기
cargo run --release -- [프로젝트.ttv | 영상 파일]
```

## 기능

- **가져오기:** 영상(mp4, mov, mkv, webm, avi …), 소리(mp3, wav, m4a, flac …), 그림(png, jpg, webp …). 왼쪽 목록이나 타임라인에 파일을 끌어다 놓으면 됩니다. 처음 넣은 영상의 크기와 프레임 수로 프로젝트가 맞춰집니다 (프로젝트 설정에서 직접 정했으면 그대로 둡니다). 휴대폰 세로 영상은 세운 채로 읽습니다.
- **타임라인:** 비디오·오디오 트랙을 원하는 만큼 둘 수 있고, 위 트랙이 아래 트랙을 덮습니다. 클립을 끌어서 옮기기(다른 트랙으로도), 가장자리를 끌어서 다듬기, 재생 위치에서 자르기, 지우기, 지우고 뒤 클립 당기기, 빈틈 메우기(영상 사이 빈 공간 당기기), 여러 클립 함께 옮기기, 복사·붙여넣기를 할 수 있습니다. 클립 끝과 재생 위치에 맞춰 붙고(붙이기), 놓은 자리의 클립은 덮어써집니다. 트랙마다 숨기기·소리 끄기·잠그기가 있습니다. 영상 클립에는 작은 그림이, 소리에는 파형이 보입니다.
- **속성:** 고른 클립의 설정을 기본·움직임·색·소리·효과 탭으로 나눠 봅니다. '떼어내기'로 클립마다 따로 창을 띄워 둘 수 있고(다른 모니터에도), 그 클립을 고르면 창이 앞으로 나옵니다. 창을 닫으면 오른쪽 칸으로 돌아옵니다.
- **화면:** 위치, 크기, 회전, 불투명도. 미리보기에서 고른 클립을 끌어 옮기고 모서리를 끌어 크기를 바꿉니다(Shift는 한 방향으로만). 화면 속 화면도 됩니다. 비율이 다른 영상은 '맞추기'(전체가 보이고 남는 곳은 띠)나 '채우기'(꽉 채우고 가장자리 잘림)를 고릅니다.
- **움직임:** 위치·크기·회전·불투명도·색 보정·음량을 시간에 따라 바꿉니다. 속성의 '＋ 움직임 만들기'를 누르고 타임라인의 클립 위에서 구간을 끈 뒤, 시작과 끝 모습을 정합니다(미리보기에서 끌어 옮겨도 됨). 움직이는 방식은 부드럽게·일정하게·멈춤, 구간은 타임라인의 노란 막대 끝을 끌어 바꿉니다.
- **들어오기·나가기:** 구간을 정할 필요 없이 고르기만 하면 되는 움직임. 서서히, 왼쪽·오른쪽·위·아래에서(으로), 커지며, 작아지며. 길이를 정할 수 있고, 클립을 옮기거나 길이를 바꿔도 따라갑니다.
- **전환:** 디졸브, 검은 화면, 흰 화면, 닦아내기(←, →), 밀어내기(←, ↑), 확대, 원형. 붙어 있는 두 클립 사이에서는 자른 곳을 가운데로 양쪽 클립을 이어 씁니다. 앞 클립 없이 쓰면 아래 트랙 위로 나타납니다.
- **색 보정:** 밝기, 대비, 채도, 색온도 (흑백·따뜻하게·시원하게).
- **글자:** 뚝딱체 Bold·Black(프로그램에 포함)과 맑은 고딕. 크기, 색, 정렬, 테두리, 그림자, 배경 상자, 여러 줄. 제목·자막 모양 몇 가지를 골라 바로 넣을 수 있습니다. 색 화면 클립도 있습니다.
- **소리:** 클립 음량(키프레임), 페이드 인·아웃(클립 위쪽 모서리를 끌어도 됨), 트랙 음량과 소리 끄기, 영상의 소리를 오디오 트랙으로 분리.
- **속도:** ×0.1 ~ ×16 (소리 높이도 함께 바뀜).
- **내보내기:** H.264 + AAC MP4. 크기(프로젝트 크기 또는 더 작게), 화질 네 단계, CPU 또는 그래픽카드(NVIDIA·AMD·인텔). 여러 CPU 코어에서 프레임을 나눠 그립니다.
- **프로젝트:** `.ttv` 파일(JSON)로 저장. 영상 파일 경로는 프로젝트 파일 기준 상대 경로도 함께 적어 두어, 폴더째 옮겨도 열립니다. 되돌리기·다시 하기(200단계).
- **프로젝트 설정:** 가로 FHD, 세로 쇼츠·릴스(1080×1920), 정사각형, HD, 4K 또는 직접 입력, 24·25·30·50·60fps, 배경색. '넣은 영상 크기에 맞추기'로 영상 크기로 되돌립니다. 글자 견본은 화면의 짧은 변에 맞춘 크기로 들어갑니다.

### 단축키

| 키 | 하는 일 |
|---|---|
| Space | 재생 / 멈춤 |
| ← → (Shift: 1초) | 한 프레임 앞뒤로 |
| Home / End | 처음 / 끝으로 |
| S, Ctrl+K | 재생 위치에서 자르기 (클립을 골랐으면 그 클립만) |
| Delete (Shift: 지우고 뒤 클립 당기기) | 고른 클립 지우기 |
| Ctrl+C / X / V | 클립 복사 / 잘라내기 / 재생 위치에 붙여넣기 |
| Ctrl+A, Esc | 모두 고르기, 고르기 풀기 |
| Ctrl+Z / Ctrl+Y | 되돌리기 / 다시 하기 |
| Ctrl+N / O / S / Shift+S | 새 프로젝트(새 탭) / 열기(새 탭) / 저장 / 다른 이름으로 저장 |
| Ctrl+W, Ctrl+Tab | 탭 닫기, 다음 탭 (Shift: 이전 탭) |
| Ctrl+I / Ctrl+E | 파일 가져오기 / 내보내기 |
| Ctrl+휠, + − | 타임라인 확대 / 축소 |
| 휠 / Alt+휠 | 타임라인 좌우 / 위아래로 움직이기 |

## 아직 없는 것

자동 자막(음성 인식), 소리 높이를 지키는 속도 조절, 크로마키, 마스크, 블러 같은 효과, 자동 저장과 복구, 프록시 편집. 미리보기와 내보내기는 CPU로 그립니다.

## 배포용 묶음 만들기

```
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

`dist\ttukttak-clip-<버전>-windows-x64\` 폴더와 같은 이름의 `.zip`이 생깁니다.
안에는 `ttukttak-clip.exe`, FFmpeg(`ffmpeg\`), `LICENSE`, 이 README가 들어 있습니다.

## 명령줄로 쓰기

창 없이 프로젝트를 만들고 고치고 내보냅니다. 사람, 스크립트, AI 에이전트 모두 씁니다.

```
ttukttak-clip --help                                     전체 사용법
ttukttak-clip --ops                                      편집 단계(JSON) 쓰는 법
ttukttak-clip --edit new 단계.json 결과.ttv                편집 단계로 프로젝트 만들기 (있는 .ttv를 고칠 수도)
ttukttak-clip --info 결과.ttv                             트랙·클립 번호·시간을 JSON으로
ttukttak-clip --sheet 결과.ttv 장면.png 12                 고르게 뽑은 장면 12장을 한 그림에
ttukttak-clip --shot 결과.ttv 3.5 장면.png                 한 장면을 그림으로
ttukttak-clip --export 결과.ttv 결과.mp4 nvidia --quality 20
ttukttak-clip --fonts 고딕                               글자 클립에 쓸 설치된 글꼴
```

편집 단계는 이렇게 씁니다 (한 줄에 하나씩, 또는 JSON 배열):

```
{"op":"project","shape":"세로","quality":1080}
{"op":"add_media","path":"촬영1.mp4","from":2,"to":8}
{"op":"add_media","path":"촬영2.mp4"}
{"op":"add_media","path":"음악.mp3","at":0}
{"op":"add_title","text":"여행 첫날","at":0,"len":3,"preset":"굵은 제목"}
{"op":"track","track":"A1","volume":0.3}
```

`--edit`는 한 단계라도 실패하면 저장하지 않고 종료 코드 1로 끝납니다.

## AI로 영상 편집하기 (MCP)

`ttukttak-clip --mcp`는 MCP(Model Context Protocol) 서버로 돌아갑니다. Claude 같은 AI가 파일을 넣고, 자르고,
글자·장면 전환·움직임을 넣고, 장면을 그림으로 보며 확인한 뒤 mp4로 내보냅니다. 창은 뜨지 않습니다.

```
claude mcp add ttukttak-clip -- "C:\경로\ttukttak-clip.exe" --mcp
```

도구: `new_project`, `open_project`, `project_info`, `probe_media`, `edit`(편집 단계), `undo`,
`render_frames`(장면을 그림으로), `save_project`, `export_video`, `list_fonts`.

## 확인용 명령

```
ttukttak-clip --demo <새.ttv> <영상> [영상…]               전환·키프레임·글자·화면 속 화면이 든 시험용 프로젝트
ttukttak-clip <프로젝트> --capture <화면.png>              창을 띄워 찍고 끝내기
                                                         (TTV_AT=초, TTV_SELECT=n, TTV_SHOW=export|settings, TTV_PLAY=1)
```

## 코드 구조

[Feature-Sliced Design](https://feature-sliced.design)을 따릅니다. 위 레이어는 아래 레이어만 쓰고, 같은 레이어의 기능끼리는 서로 쓰지 않습니다(`cargo test`의 `layers` 시험이 확인).

```
src/
  app/        창 전체: 상태, 메뉴, 도구 모음(toolbar), 단축키, 파일, 속성 칸·따로 뜬 속성 창(side), 점검용 실행(checks)
              창 없이: cli (명령줄), mcp (AI 도구용 서버), ops (편집 단계), headless (장면 그림·내보내기),
              describe (프로젝트를 JSON으로)
  widgets/    timeline (트랙·클립·재생 위치), viewer (미리보기와 손잡이),
              inspector (아래 기능들의 설정을 모아 보여 줌), library (미디어·글자·전환 목록)
  features/   playback (미리보기·소리 출력), export (MP4 만들기), import (파일 읽기),
              history (되돌리기), titles (글자·색 화면), transition (전환),
              transform (위치·크기·회전), color_grade (색 보정), clip_audio (음량·페이드),
              speed (속도), movement (움직임), motion (들어오기·나가기)
  entities/   project  model · anim (키프레임) · moves (움직임 구간) · edit (편집 동작) · api (.ttv 읽고 쓰기) · ui (값 줄)
              media    api (ffprobe, 프레임·소리 읽기) · library (썸네일·파형) · 디코더 모음
              render   한 프레임 합성, 전환, 색 보정, 글자, 소리 섞기
  shared/     ui (테마, 아이콘, 도구 버튼, 썸네일 텍스처) · lib (FFmpeg 찾기·실행, 시간 표기)
```

## 라이선스

GPL-3.0-or-later. FFmpeg(GPL)는 따로 실행되는 프로그램으로 함께 배포합니다. 그 밖에 쓰는 것과 라이선스는 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있습니다.
