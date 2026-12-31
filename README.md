# SoundCloud Discord RPC

[![GitHub release](https://img.shields.io/github/v/release/Pr1x-A/soundcloud-rpc?style=flat-square)](https://github.com/Pr1x-A/soundcloud-rpc/releases/latest)
[![GitHub downloads](https://img.shields.io/github/downloads/Pr1x-A/soundcloud-rpc/total?style=flat-square)](https://github.com/Pr1x-A/soundcloud-rpc/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Chromium-2b7489?style=flat-square)](#)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)

A lightweight Chromium extension and Rust companion app that shows the track you are listening to on SoundCloud in Discord Rich Presence.

The extension reads the player state from SoundCloud and sends it to the companion over native messaging. The companion talks to the local Discord client and updates Rich Presence only when something changes. No Discord application setup is required: a shared Application ID is built in.

## Languages / Языки

<details open>
<summary><b>English</b></summary>

### Features

- Track title, artist, artwork, progress bar and an "Open in SoundCloud" button.
- Parsing for combined titles like `Artist - Track`: the parsed artist is shown instead of the uploader name.
- Low CPU and network usage: the activity updates on track change, pause/resume, seek and a 30 second heartbeat.
- No network requests from the extension. Everything goes through native messaging and the local Discord IPC pipe.
- Optional `config.json` for a custom Discord Application ID and toggles for paused state, progress bar and button.
- GUI setup for the companion app: installs it for the current user and can also unpack the browser extension.

### Track title parsing

Uploaders often put both the artist and the track name in a single SoundCloud title. The companion splits titles in the `Artist - Track` format and shows the track and the artist separately. It also recognizes the reverse `Track - Artist` order when the uploader name or a known artist makes the order clear.

Example:

```text
SoundCloud:
ECORADIOCHILE
The Beatles - And I Love Her

Discord:
And I Love Her
The Beatles
```

Title parsing first looks for separator candidates with simple rules, then a small model (12 features, 6 hidden units) scores each candidate. The model weights live in `host/src/title_parse.rs`. To retrain and print new weights, run `node tools/train_title_split_nn.mjs`.

### Installation

#### Option 1: Download the release

1. Download `SoundCloud-RPC-Setup.exe` from the [latest release](https://github.com/Pr1x-A/soundcloud-rpc/releases/latest).
2. Run it and click Install. The setup window is in English. No administrator rights or console needed. The setup installs the companion to `%LOCALAPPDATA%\SoundCloudDiscordRPC` and unpacks the browser extension into the `extension` folder there.
3. Open `chrome://extensions` (or `edge://extensions`), enable Developer mode, click "Load unpacked" and select the `extension` folder from the install folder.
4. Restart the browser, start Discord and play a track on SoundCloud.

The install folder can be opened with the "Open folder" button in the setup window. If you prefer the standalone files, download `soundcloud-rpc.exe`, run `.\soundcloud-rpc.exe --install` in PowerShell and load the extension from `soundcloud-rpc-extension-v1.1.1.zip`.

The extension ID is fixed by the `key` field in `extension/manifest.json` (`gbbbfhhkckcooibnhkliankhikholbib`) and matches `allowed_origins` in the host manifest.

#### Option 2: Build from source

See [Build from source](#build-from-source) below.

### Configuration (optional)

The config file is `%LOCALAPPDATA%\SoundCloudDiscordRPC\config.json`. If the file is missing or `client_id` is empty, the built in Discord Application ID is used.

```json
{
  "client_id": "",
  "show_paused": true,
  "show_progress": true,
  "show_button": true
}
```

- `client_id`: custom Discord Application ID. Create an application at https://discord.com/developers/applications if you want a different app name in your Discord status.
- `show_paused`: show the track while it is paused.
- `show_progress`: show the progress bar.
- `show_button`: show the "Open in SoundCloud" button.

The config is reloaded on every connection to Discord. If the companion is already connected, click the reconnect button in the extension popup or reload the browser.

### How it works

- The `extension/bridge.js` script runs in the page context, reads Media Session metadata and the SoundCloud player DOM, and listens to audio events.
- The extension sends state changes over native messaging (stdin/stdout pipes) only on track change, pause/resume, seek and a 30 second heartbeat.
- The Rust companion keeps one connection to the local Discord IPC pipe (`\\.\pipe\discord-ipc-N`).
- `SET_ACTIVITY` is sent only when the activity changes. The current position is passed as a timestamp, so there is no need to update every second.
- If Discord rejects external artwork, the companion retries once without the image.

### Troubleshooting

| Problem | Fix |
| --- | --- |
| `Specified native messaging host not found` | Run `SoundCloud-RPC-Setup.exe` and click Reinstall, or run `soundcloud-rpc.exe --install`, then restart the browser. Make sure the extension is loaded from the matching `extension/manifest.json`. |
| `Invalid Client ID` in the popup | The custom `client_id` in `config.json` is invalid. Clear it to use the built in application. |
| Discord is not running | Start the desktop Discord app. The web version does not expose Discord IPC. The companion reconnects automatically. |
| Nothing is shown while paused | Check `show_paused` in `config.json`. |
| Need details | Check `%LOCALAPPDATA%\SoundCloudDiscordRPC\host.log`. The log is truncated when it grows over 512 KB. |

Useful flags and environment variables:

- `--help`, `--quiet` (no message boxes), `--client-id <id>`
- `SOUNDCLOUD_RPC_CLIENT_ID`: overrides the client ID
- `SOUNDCLOUD_RPC_CONFIG`: path to a custom config file
- `SOUNDCLOUD_RPC_PIPE_BASE`: debug offset for the Discord pipe index

### Uninstall

Run `SoundCloud-RPC-Setup.exe` again and click Uninstall. This removes the companion, its files and the native messaging registration. Remove the extension manually on `chrome://extensions`.

For command line use, run `.\SoundCloud-RPC-Setup.exe --uninstall --quiet`. The standalone `.\soundcloud-rpc.exe --uninstall` only removes the registration and keeps the files in `%LOCALAPPDATA%\SoundCloudDiscordRPC`.

### Build from source

Requirements: Windows, Rust (edition 2021) and .NET Framework 4 (the C# compiler is included in Windows).

```powershell
git clone https://github.com/Pr1x-A/soundcloud-rpc.git
cd soundcloud-rpc\host
cargo build --release
copy target\release\soundcloud-rpc.exe ..\dist\soundcloud-rpc.exe
powershell -ExecutionPolicy Bypass -File ..\installer\build.ps1
```

The extension has no build step: load the `extension` folder directly. The companion uses Windows named pipes and overlapped I/O, so it only builds and runs on Windows. The installer script packages `dist\soundcloud-rpc.exe` and the `extension` folder into `dist\SoundCloud-RPC-Setup.exe`.

### Tests

```powershell
cd host
cargo test
```

### Project structure

| Path | Description |
| --- | --- |
| `extension/` | Manifest V3 extension: `bridge.js`, `content.js`, `background.js` and the popup |
| `host/` | Rust companion app (only dependency: `serde_json`) |
| `installer/` | C# WinForms setup wizard and its build script |
| `tools/train_title_split_nn.mjs` | Offline training script for the title parsing model |
| `dist/soundcloud-rpc.exe` | Companion binary for Windows x64 |
| `dist/SoundCloud-RPC-Setup.exe` | GUI installer for Windows x64 |

</details>

<details>
<summary><b>Русский</b></summary>

### Возможности

- Название трека, исполнитель, обложка, прогресс-бар и кнопка "Открыть в SoundCloud".
- Разбор названий вида `Исполнитель - Трек`: разобранный исполнитель показывается вместо имени загрузчика.
- Низкая нагрузка на CPU и сеть: активность обновляется при смене трека, паузе и возобновлении, перемотке и раз в 30 секунд.
- Расширение не делает сетевых запросов. Вся связь идет через native messaging и локальный IPC-пайп Discord.
- Необязательный `config.json` для своего Discord Application ID и переключателей паузы, прогресс-бара и кнопки.
- GUI-установщик companion-приложения: ставит его для текущего пользователя и может распаковать расширение для браузера.

### Разбор названий треков

Загрузчики часто пишут исполнителя и название трека в одну строку. Companion разделяет названия вида `Исполнитель - Трек` и показывает трек и исполнителя отдельно. Обратный порядок `Трек - Исполнитель` тоже распознается, если сторону подсказывает имя загрузчика или известный исполнитель.

Пример:

```text
SoundCloud:
dsh.dv
Дайте танк (!) - утро

Discord:
утро
Дайте танк (!)
```

Сначала простые правила находят кандидатов на разделитель, затем небольшая модель (12 признаков, 6 скрытых нейронов) оценивает каждого кандидата. Веса лежат в `host/src/title_parse.rs`. Переобучить модель и вывести новые веса: `node tools/train_title_split_nn.mjs`.

### Установка

#### Вариант 1: скачать релиз

1. Скачайте `SoundCloud-RPC-Setup.exe` со страницы [последнего релиза](https://github.com/Pr1x-A/soundcloud-rpc/releases/latest).
2. Запустите его и нажмите `Install`. Окно установщика на английском языке. Права администратора и консоль не нужны. Установщик ставит companion в `%LOCALAPPDATA%\SoundCloudDiscordRPC` и распаковывает расширение для браузера в папку `extension` внутри папки установки.
3. Откройте `chrome://extensions` (или `edge://extensions`), включите режим разработчика, нажмите "Загрузить распакованное расширение" и выберите папку `extension` из папки установки.
4. Перезапустите браузер, запустите Discord и включите трек на SoundCloud.

Папку установки можно открыть кнопкой `Open folder` в окне установщика. Если удобнее использовать отдельные файлы, скачайте `soundcloud-rpc.exe`, выполните `.\soundcloud-rpc.exe --install` в PowerShell и загрузите расширение из `soundcloud-rpc-extension-v1.1.1.zip`.

ID расширения зафиксирован полем `key` в `extension/manifest.json` (`gbbbfhhkckcooibnhkliankhikholbib`) и совпадает с `allowed_origins` в манифесте хоста.

#### Вариант 2: собрать из исходников

См. раздел [Сборка из исходников](#сборка-из-исходников) ниже.

### Настройки (необязательно)

Файл настроек: `%LOCALAPPDATA%\SoundCloudDiscordRPC\config.json`. Если файла нет или поле `client_id` пустое, используется встроенный Discord Application ID.

```json
{
  "client_id": "",
  "show_paused": true,
  "show_progress": true,
  "show_button": true
}
```

- `client_id`: свой Discord Application ID. Создайте приложение на https://discord.com/developers/applications, если нужно другое имя приложения в статусе Discord.
- `show_paused`: показывать трек на паузе.
- `show_progress`: показывать прогресс-бар.
- `show_button`: показывать кнопку "Открыть в SoundCloud".

Конфиг перечитывается при каждом подключении к Discord. Если companion уже подключен, нажмите кнопку переподключения в попапе расширения или перезагрузите браузер.

### Как это работает

- Скрипт `extension/bridge.js` работает в контексте страницы, читает метаданные Media Session и DOM плеера SoundCloud, а также слушает события аудио.
- Расширение отправляет изменения состояния через native messaging (пайпы stdin/stdout) только при смене трека, паузе и возобновлении, перемотке и раз в 30 секунд.
- Rust-companion держит одно подключение к локальному IPC-пайпу Discord (`\\.\pipe\discord-ipc-N`).
- `SET_ACTIVITY` отправляется только при изменении активности. Текущая позиция передается через timestamp, поэтому обновлять статус каждую секунду не нужно.
- Если Discord отклоняет внешнюю обложку, companion один раз повторяет отправку без картинки.

### Диагностика

| Проблема | Решение |
| --- | --- |
| `Specified native messaging host not found` | Запустите `SoundCloud-RPC-Setup.exe` и нажмите `Reinstall` или выполните `soundcloud-rpc.exe --install`, затем перезапустите браузер. Убедитесь, что расширение загружено из подходящего `extension/manifest.json`. |
| `Invalid Client ID` в попапе | В `config.json` указан неверный `client_id`. Очистите поле, чтобы вернуться к встроенному приложению. |
| Discord не запущен | Запустите десктопное приложение Discord. Веб-версия не дает доступа к Discord IPC. Companion переподключится сам. |
| На паузе ничего не показывается | Проверьте `show_paused` в `config.json`. |
| Нужны подробности | Смотрите `%LOCALAPPDATA%\SoundCloudDiscordRPC\host.log`. Лог очищается при размере больше 512 КБ. |

Полезные флаги и переменные окружения:

- `--help`, `--quiet` (без окон с сообщениями), `--client-id <id>`
- `SOUNDCLOUD_RPC_CLIENT_ID`: переопределяет client ID
- `SOUNDCLOUD_RPC_CONFIG`: путь к своему файлу конфигурации
- `SOUNDCLOUD_RPC_PIPE_BASE`: отладочный сдвиг индекса пайпа Discord

### Удаление

Запустите `SoundCloud-RPC-Setup.exe` еще раз и нажмите `Uninstall`. Установщик удалит companion, его файлы и регистрацию native messaging host. Расширение нужно удалить вручную на странице `chrome://extensions`.

Для командной строки доступна команда `.\SoundCloud-RPC-Setup.exe --uninstall --quiet`. Отдельная команда `.\soundcloud-rpc.exe --uninstall` удаляет только регистрацию и оставляет файлы в `%LOCALAPPDATA%\SoundCloudDiscordRPC`.

### Сборка из исходников

Нужны Windows, Rust (edition 2021) и .NET Framework 4 (компилятор C# уже входит в Windows).

```powershell
git clone https://github.com/Pr1x-A/soundcloud-rpc.git
cd soundcloud-rpc\host
cargo build --release
copy target\release\soundcloud-rpc.exe ..\dist\soundcloud-rpc.exe
powershell -ExecutionPolicy Bypass -File ..\installer\build.ps1
```

Расширение собирать не нужно: папка `extension` загружается как есть. Companion использует именованные пайпы Windows и overlapped I/O, поэтому собирается и работает только на Windows. Скрипт сборки установщика упаковывает `dist\soundcloud-rpc.exe` и папку `extension` в `dist\SoundCloud-RPC-Setup.exe`.

### Тесты

```powershell
cd host
cargo test
```

### Структура проекта

| Путь | Описание |
| --- | --- |
| `extension/` | Расширение Manifest V3: `bridge.js`, `content.js`, `background.js` и попап |
| `host/` | Rust-companion (единственная зависимость: `serde_json`) |
| `installer/` | GUI-установщик на C# WinForms и скрипт его сборки |
| `tools/train_title_split_nn.mjs` | Скрипт обучения модели разбора названий |
| `dist/soundcloud-rpc.exe` | Companion для Windows x64 |
| `dist/SoundCloud-RPC-Setup.exe` | GUI-установщик для Windows x64 |

</details>
