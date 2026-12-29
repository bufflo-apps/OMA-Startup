# OMA-Startup

Startup manager for Linux (OneMoreApp), an Autoruns-style core only:
see what starts at login, turn entries on/off, add your own, delete
yours to the trash. Rust + Tauri. Pastel caramel icon and theme by
default, 10 themes, English default / Korean in Settings.
No root, no password, nothing runs automatically.

## Build

```sh
./build-appimage.sh --install-deps --install
```

## How it works

- **List** merges two sources:
  - Login apps: `~/.config/autostart/*.desktop` (yours) merged over
    `/etc/xdg/autostart/*.desktop` (system, shown read-only). A user
    file with the same name shadows the system one and is shown once
    as "My copy (shadows system)".
  - systemd user services: `systemctl --user list-unit-files` for
    services that can be turned on/off (enabled / disabled / masked).
    Static/indirect units cannot be enabled or disabled, so they are
    not listed.
  Search by name/command/file, filter by source, "only turned on".
  Every row shows its command and where it comes from.
- **Turn on/off, preview first.** The switch and the detail button both
  open a preview with the exact change, then need one confirmation:
  - Your autostart file: only `Hidden=` / `X-GNOME-Autostart-enabled=`
    are flipped; every other line stays byte-for-byte.
  - A system entry: the original is **never edited**. Turning it off
    writes a user copy with `Hidden=true` that shadows it (the XDG
    way). Deleting that copy later brings the system entry back.
  - A systemd service: `systemctl --user enable/disable <unit>`,
    **without `--now`** — nothing is started or stopped right now;
    it only changes the next login.
- **Core services are blocked from turning off** (🔒): dbus, pipewire /
  wireplumber / pulseaudio, xdg-desktop-portal, gnome-keyring,
  at-spi, dconf, polkit, kwallet and similar session pieces. Turning
  something back on is never blocked. Important-but-sometimes-off
  pieces (input method, network applet, bluetooth, desktop shell…)
  get a strong warning and an "I understand" checkbox.
- **Add new entry**: name + command (+ optional comment). Preview shows
  the exact `.desktop` file that will be written to your autostart
  folder. The command is not run now; it runs at your next login.
- **Delete** only works on your own autostart files (system entries
  and systemd services cannot be deleted here) and moves the file to
  the freedesktop trash (`~/.local/share/Trash`) after a preview and
  confirmation, so it can be restored.
- After every change the list is refreshed and the result is verified
  against it; progress, completion and failure are shown.
- Settings live in `~/.local/share/omastartup/settings.json`.

v4 adds: edit name/command/comment, start delay (X-GNOME-Autostart-Delay /
systemd timer), boot impact (systemd-analyze blame/critical-chain),
timer/socket units, cron/at and system services read-only, broken-entry
detection (missing Exec, duplicates, permissions), change history,
snapshot save/restore, export/import, profiles, run-once, journal log,
conditional wrapper, favorites/notes/tags, exec autocomplete.
Security: restricted CSP, withGlobalTauri off, no innerHTML with external
strings, argument arrays, backup (.bak-v4) before overwrite, preview+confirm.
Speed: parallel listing, systemctl show cache (30s), virtual-scroll list,
focus-based change check (no polling).

Version: omastartup-v4 · v0.4.0

---

# OMA-Startup (한국어)

리눅스 시작 프로그램 관리자 (OneMoreApp). Autoruns 대용 핵심만:
로그인할 때 뭐가 시작되는지 보고, 켜고 끄고, 내 항목을 추가하고,
내 항목은 휴지통으로 지워요. Rust + Tauri. 파스텔 카라멜 아이콘·테마
기본, 테마 10종, 영어 기본 / 설정에서 한국어.
루트·비밀번호 없이, 자동으로 실행되는 건 없어요.

## 빌드

```sh
./build-appimage.sh --install-deps --install
```

## 사용법

- **목록**은 두 곳을 합쳐요:
  - 로그인 앱: `~/.config/autostart/*.desktop`(내 것)이
    `/etc/xdg/autostart/*.desktop`(시스템, 읽기 전용으로 표시) 위에
    겹쳐요. 같은 이름의 내 파일이 시스템 것을 가리면 "내 복사본
    (시스템을 가림)"으로 한 번만 나와요.
  - systemd 사용자 서비스: 켜고 끌 수 있는 서비스만
    (enabled / disabled / masked) 보여줘요. static/indirect는 켜고
    끌 수 없어서 목록에 없어요.
  이름·명령·파일 검색, 출처 필터, "켜진 것만"이 돼요. 모든 줄에
  명령과 출처가 나와요.
- **켜기/끄기는 미리보기 먼저.** 스위치도, 오른쪽 버튼도 정확한
  변경 내용을 보여주고 확인을 한 번 받아요:
  - 내 자동시작 파일: `Hidden=` / `X-GNOME-Autostart-enabled=`만
    뒤집고 나머지 줄은 그대로 둬요.
  - 시스템 항목: 원본은 **절대 고치지 않아요.** 끄면 `Hidden=true`인
    사용자 복사본이 생겨서 가려요 (XDG 방식). 나중에 그 복사본을
    지우면 시스템 항목이 돌아와요.
  - systemd 서비스: `systemctl --user enable/disable <unit>`을
    **`--now` 없이** 실행해요. 지금 시작·중지되지 않고 다음
    로그인부터 적용돼요.
- **핵심 서비스 끄기는 차단** (🔒): dbus, pipewire / wireplumber /
  pulseaudio, xdg-desktop-portal, gnome-keyring, at-spi, dconf,
  polkit, kwallet 같은 세션 핵심이에요. 다시 켜는 건 막지 않아요.
  입력기·네트워크 애플릿·블루투스·데스크톱 셸처럼 중요하지만 가끔
  끄는 것은 강한 경고와 "이해했어요" 체크가 필요해요.
- **새 항목 추가**: 이름 + 명령 (+ 선택 설명). 내 자동시작 폴더에
  쓸 `.desktop` 파일 내용 그대로를 미리 보여줘요. 명령은 지금
  실행되지 않고 다음 로그인 때 실행돼요.
- **삭제**는 내 자동시작 파일만 돼요 (시스템 항목·systemd 서비스는
  여기서 못 지워요). 미리보기+확인 후 휴지통
  (`~/.local/share/Trash`)으로 옮겨서 되돌릴 수 있어요.
- 변경 후에는 목록을 새로고쳐 실제로 적용됐는지 확인하고,
  진행·완료·실패를 보여줘요.
- 설정은 `~/.local/share/omastartup/settings.json`에 저장돼요.

v4 추가: 이름·명령·설명 수정, 시작 지연, 부팅 영향도, 타이머/소켓, cron·at·시스템 서비스 읽기 전용, 깨진 항목 탐지, 변경 이력, 스냅샷·내보내기/가져오기, 프로필, 지금 실행, journal 로그, 조건부 실행, 즐겨찾기·메모·태그. CSP 제한, 백업 후 교체, 미리보기+확인.

버전: omastartup-v4 · v0.4.0
