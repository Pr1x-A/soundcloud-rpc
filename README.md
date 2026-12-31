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
- One command installer for Chrome, Edge, Brave, Chromium and Yandex Browser.

### Track examples by region

Uploaders often put both the artist and the track name in a single SoundCloud title. The companion splits such titles and shows the track on the first line and the artist on the second line.

<details>
<summary><b>Show examples</b></summary>

| Region | SoundCloud title | Uploader | Discord shows (title / artist) |
| --- | --- | --- | --- |
| US / global | `The Weeknd - Blinding Lights` | The Weeknd | Blinding Lights / The Weeknd |
| US / global | `Linkin Park - In the End` | Linkin Park | In the End / Linkin Park |
| Australia | `AC / DC - Back in Black` | AC/DC | Back in Black / AC / DC |
| Russia / CIS | `Где Фантом? - Старик` | жаворонок кишок | Старик / Где Фантом? |
| Russia / CIS | `MiyaGi & Andy Panda - Utopia` | MiyaGi | Utopia / MiyaGi & Andy Panda |
| Russia / CIS | `Каспийский Груз - Тает лёд` | Каспийский Груз | Тает лёд / Каспийский Груз |

A plain track name is left as is: `Я не буду спать` by `Автоспорт` stays `Я не буду спать` / `Автоспорт`.

</details>

Title parsing first looks for separator candidates with simple rules, then a small model (12 features, 6 hidden units) scores each candidate. The model weights live in `host/src/title_parse.rs`. To retrain and print new weights, run `node tools/train_title_split_nn.mjs`.

### Installation

#### Option 1: Download the release

1. Download `soundcloud-rpc.exe` from the [latest release](https://github.com/Pr1x-A/soundcloud-rpc/releases/latest).
2. Open PowerShell in the download folder and run:

   ```powershell
   .\soundcloud-rpc.exe --install
   ```

   The installer copies the app to `%LOCALAPPDATA%\SoundCloudDiscordRPC`, creates a `config.json` template and registers the native messaging host for Chromium based browsers.
3. Download `soundcloud-rpc-extension-v1.0.0.zip` from the same release and unzip it, or use the `extension` folder from this repository.
4. Open `chrome://extensions` (or `edge://extensions`), enable Developer mode, click "Load unpacked" and select the `extension` folder.
5. Restart the browser, start Discord and play a track on SoundCloud.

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
| `Specified native messaging host not found` | Run `soundcloud-rpc.exe --install`, then restart the browser. Make sure the extension is loaded from the matching `extension/manifest.json`. |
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

```powershell
.\soundcloud-rpc.exe --uninstall
```

This removes the registry entries and the host manifest. The `%LOCALAPPDATA%\SoundCloudDiscordRPC` folder (config, log and exe) stays in place and can be deleted manually after closing the browser. Remove the extension from `chrome://extensions`.

### Build from source

Requirements: Windows and Rust (edition 2021).

```powershell
git clone https://github.com/Pr1x-A/soundcloud-rpc.git
cd soundcloud-rpc\host
cargo build --release
copy target\release\soundcloud-rpc.exe ..\dist\soundcloud-rpc.exe
```

The extension has no build step: load the `extension` folder directly. The companion uses Windows named pipes and overlapped I/O, so it only builds and runs on Windows.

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
| `tools/train_title_split_nn.mjs` | Offline training script for the title parsing model |
| `dist/soundcloud-rpc.exe` | Release binary for Windows x64 |

</details>

<details>
<summary><b>Русский</b></summary>

### Возможности

- Название трека, исполнитель, обложка, прогресс-бар и кнопка "Открыть в SoundCloud".
- Разбор названий вида `Исполнитель - Трек`: разобранный исполнитель показывается вместо имени загрузчика.
- Низкая нагрузка на CPU и сеть: активность обновляется при смене трека, паузе и возобновлении, перемотке и раз в 30 секунд.
- Расширение не делает сетевых запросов. Вся связь идет через native messaging и локальный IPC-пайп Discord.
- Необязательный `config.json` для своего Discord Application ID и переключателей паузы, прогресс-бара и кнопки.
- Установщик одной командой для Chrome, Edge, Brave, Chromium и Yandex Browser.

### Примеры треков по регионам

Загрузчики часто пишут исполнителя и название трека в одну строку. Companion разделяет такое название и показывает трек в первой строке, а исполнителя во второй.

<details>
<summary><b>Показать примеры</b></summary>

| Регион | Название в SoundCloud | Загрузчик | Discord показывает (трек / исполнитель) |
| --- | --- | --- | --- |
| Россия / СНГ | `Где Фантом? - Старик` | жаворонок кишок | Старик / Где Фантом? |
| Россия / СНГ | `MiyaGi & Andy Panda - Utopia` | MiyaGi | Utopia / MiyaGi & Andy Panda |
| Россия / СНГ | `Каспийский Груз - Тает лёд` | Каспийский Груз | Тает лёд / Каспийский Груз |
| США / мир | `The Weeknd - Blinding Lights` | The Weeknd | Blinding Lights / The Weeknd |
| США / мир | `Linkin Park - In the End` | Linkin Park | In the End / Linkin Park |
| Австралия | `AC / DC - Back in Black` | AC/DC | Back in Black / AC / DC |

Если в названии нет разделителя, все остается как есть: `Я не буду спать` от `Автоспорт` так и показывается как `Я не буду спать` / `Автоспорт`.

</details>

Сначала простые правила находят кандидатов на разделитель, затем небольшая модель (12 признаков, 6 скрытых нейронов) оценивает каждого кандидата. Веса лежат в `host/src/title_parse.rs`. Переобучить модель и вывести новые веса: `node tools/train_title_split_nn.mjs`.

### Установка

#### Вариант 1: скачать релиз

1. Скачайте `soundcloud-rpc.exe` со страницы [последнего релиза](https://github.com/Pr1x-A/soundcloud-rpc/releases/latest).
2. Откройте PowerShell в папке загрузки и выполните:

   ```powershell
   .\soundcloud-rpc.exe --install
   ```

   Установщик копирует программу в `%LOCALAPPDATA%\SoundCloudDiscordRPC`, создает шаблон `config.json` и регистрирует native messaging host для браузеров на Chromium.
3. Скачайте `soundcloud-rpc-extension-v1.0.0.zip` из того же релиза и распакуйте его, либо используйте папку `extension` из репозитория.
4. Откройте `chrome://extensions` (или `edge://extensions`), включите режим разработчика, нажмите "Загрузить распакованное расширение" и выберите папку `extension`.
5. Перезапустите браузер, запустите Discord и включите трек на SoundCloud.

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
| `Specified native messaging host not found` | Выполните `soundcloud-rpc.exe --install` и перезапустите браузер. Убедитесь, что расширение загружено из подходящего `extension/manifest.json`. |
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

```powershell
.\soundcloud-rpc.exe --uninstall
```

Команда удаляет записи в реестре и манифест хоста. Папка `%LOCALAPPDATA%\SoundCloudDiscordRPC` (конфиг, лог и exe) остается на месте, ее можно удалить вручную после закрытия браузера. Расширение удаляется на странице `chrome://extensions`.

### Сборка из исходников

Нужны Windows и Rust (edition 2021).

```powershell
git clone https://github.com/Pr1x-A/soundcloud-rpc.git
cd soundcloud-rpc\host
cargo build --release
copy target\release\soundcloud-rpc.exe ..\dist\soundcloud-rpc.exe
```

Расширение собирать не нужно: папка `extension` загружается как есть. Companion использует именованные пайпы Windows и overlapped I/O, поэтому собирается и работает только на Windows.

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
| `tools/train_title_split_nn.mjs` | Скрипт обучения модели разбора названий |
| `dist/soundcloud-rpc.exe` | Release-бинарник для Windows x64 |

</details>
