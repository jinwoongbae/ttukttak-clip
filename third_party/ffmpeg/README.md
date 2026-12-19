# FFmpeg (영상·소리 읽기와 쓰기)

뚝딱클립은 영상과 소리 파일을 FFmpeg로 읽고(`ffprobe.exe`, `ffmpeg.exe`), 내보낼 때도 FFmpeg로 H.264·AAC MP4를 만듭니다.
프로그램과는 따로 실행되는 프로그램으로 쓰며(파이프로 그림과 소리를 주고받음), 프로그램 안에 링크하지 않습니다.

| 파일 | 출처 | 라이선스 |
|---|---|---|
| `ffmpeg.exe`, `ffprobe.exe` | FFmpeg 9.1 "essentials" 빌드 (gyan.dev) | GPL-3.0-or-later (libx264 등 GPL 부품 포함) |

- 배포판: <https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip>
  - SHA-256: `b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd`
- 소스: <https://ffmpeg.org/releases/> (9.1), 빌드에 쓰인 부품의 목록과 버전은 위 묶음의 `README.txt`

실행 파일은 저장소에 넣지 않습니다. `scripts\fetch_ffmpeg.ps1`가 받아서 해시를 확인한 뒤 이 폴더에 둡니다.

## 배포할 때

배포 묶음에는 이 폴더를 프로그램 옆 `ffmpeg\`로 넣습니다(`ttukttak-clip.exe` 옆의 `ffmpeg\ffmpeg.exe`).
GPL은 실행 파일을 배포하는 쪽이 그에 맞는 소스를 받을 수 있게 하도록 요구합니다.
설치 파일을 배포할 때는 FFmpeg 9.1 소스 묶음과 빌드에 들어간 부품(libx264 등)의 소스를 같은 다운로드 페이지에 함께 올려 두세요.
