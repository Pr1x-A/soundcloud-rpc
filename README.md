# SoundCloud → Discord RPC

Расширение для Chromium-браузеров + лёгкое Windows-приложение (Rust), которое показывает текущий трек из SoundCloud в Discord Rich Presence: «Listening to …», название трека, исполнитель, прогресс-бар, обложка и кнопка «Открыть в SoundCloud».

## Состав

| Путь | Что это |
| --- | --- |
| `extension/` | MV3-расширение: `bridge.js` (MAIN world, читает плеер), `content.js`, `background.js`, попап со статусом |
| `host/` | Companion-приложение на Rust (зависимость — `serde_json`) |
| `tools/train_title_split_nn.mjs` | Скрипт обучения модели для разбора «Исполнитель - Название» |
| `dist/soundcloud-rpc.exe` | Собранный release-бинарник (~460 КБ) |

## Разбор «Исполнитель - Название»

Если в названии трека встречается разделитель (` - `, ` – `, ` — `, `|`, `//`, `/`, `—`/`–` без пробелов), companion пытается разделить строку на исполнителя и название: в карточке в первой строке остаётся название трека, во второй — исполнитель (вместо имени загрузившего). Пример: `Где Фантом? - Старик` (загрузчик «жаворонок кишок») → **Старик** / **Где Фантом?**.

Порядок разбора:
- правила находят всех кандидатов на границу;
- небольшая сеть `12 признаков → 6 tanh-нейронов → sigmoid` оценивает каждого кандидата (тип и вес разделителя, длины частей, вложенные разделители, признаки нумерации трека, ключевые слова вроде prod./remix/feat, сходство с именем загрузчика);
- если вероятность ≥ 0.5, берётся лучший кандидат; иначе название и загрузчик остаются как были (`Я не буду спать` / `Автоспорт` не ломается).

Веса находятся в `host/src/title_parse.rs`. Переобучить и вывести новые веса: `node tools/train_title_split_nn.mjs`.

## Как это работает

- **Сеть:** расширение не делает сетевых запросов. Связь с companion идёт через native messaging (stdin/stdout, процесс запускает браузер), companion общается с Discord через локальный named pipe `\\.\pipe\discord-ipc-N`.
- **Плеер:** вкладка SoundCloud раз в секунду проверяет `currentTime`/`paused` у аудио-элемента и слушает события `play/pause/seeked` и `MediaSession`. Сообщение в companion уходит при смене трека, паузе, перемотке и раз в 30 с; при отсутствии активного трека companion ждёт данных на stdin, при активном — события обрабатываются через overlapped I/O.
- **Discord IPC:** `SET_ACTIVITY` отправляется только при изменении активности; позиция трека передаётся через timestamps, поэтому обновления раз в секунду не нужны.
- Если Discord отклоняет внешнюю обложку, companion один раз повторяет отправку без картинки.

## Установка

В companion встроен общий Discord Application ID `1587974001291038772` (приложение «SoundCloud»). Создавать своё приложение нужно, только если хочется другое имя в статусе (см. «Настройки» ниже).

1. **Установите companion:**
   ```
   dist\soundcloud-rpc.exe --install
   ```
   Программа копирует себя и manifest в `%LOCALAPPDATA%\SoundCloudDiscordRPC`, создаёт шаблон `config.json` и прописывает native messaging host в `HKCU` для Chrome, Edge, Brave, Chromium и Yandex Browser.
2. **Загрузите расширение:**
   - `chrome://extensions` (Edge: `edge://extensions`) → включите «Режим разработчика» → «Загрузить распакованное расширение» → выберите папку `extension`;
   - ID расширения зафиксирован ключом в `manifest.json` (`gbbbfhhkckcooibnhkliankhikholbib`) и совпадает с `allowed_origins` в manifest хоста.
3. **Перезагрузите браузер** (чтобы он подхватил запись в реестре), запустите Discord, откройте SoundCloud и включите трек.
4. Значок расширения открывает попап: статус companion/Discord, текущий трек, кнопка переподключения.

### Настройки (необязательно)

`%LOCALAPPDATA%\SoundCloudDiscordRPC\config.json` (если файла нет или `client_id` пустой — используется встроенный Application ID):

```json
{
  "client_id": "",
  "show_paused": true,
  "show_progress": true,
  "show_button": true
}
```

- `client_id` — свой Discord Application ID (https://discord.com/developers/applications → New Application → Application ID), если нужно своё имя приложения в статусе;
- `show_paused` — показывать трек на паузе (с пометкой `⏸` и без таймера);
- `show_progress` — показывать прогресс-бар;
- `show_button` — кнопка «Открыть в SoundCloud».

Конфиг перечитывается при каждом подключении к Discord; если хост уже подключён, нажмите «Переподключить companion» в попапе расширения или перезагрузите браузер.

## Удаление

```
dist\soundcloud-rpc.exe --uninstall
```
Удаляет записи в реестре и manifest хоста. Папка `%LOCALAPPDATA%\SoundCloudDiscordRPC` (config.json, host.log, exe) остаётся — её можно удалить вручную после закрытия браузера. Расширение удаляется на странице `chrome://extensions`.

## Диагностика

- **Лог companion:** `%LOCALAPPDATA%\SoundCloudDiscordRPC\host.log` (ротация при >512 КБ).
- **`Specified native messaging host not found`** в попапе: не выполнен `--install` или браузер не перезапущен после установки; проверьте, что папка расширения загружена именно с этим `manifest.json`.
- **`Discord отклонил подключение: Invalid Client ID`**: неверный `client_id`, указанный вами в `config.json` (очистите поле, чтобы вернуться к встроенному приложению).
- **«Discord не запущен»**: запустите десктопный Discord (веб-версия в браузере не даёт IPC); companion сам переподключится.
- **На паузе ничего не показывается**: проверьте `show_paused`.
- Полезные флаги: `--help`, `--quiet` (без MessageBox, например для скриптов), `--client-id <id>`. Переменные окружения: `SOUNDCLOUD_RPC_CLIENT_ID` (переопределить client_id), `SOUNDCLOUD_RPC_CONFIG` (путь к конфигу), `SOUNDCLOUD_RPC_PIPE_BASE` (отладочный сдвиг индекса Discord-пайпа).

## Сборка из исходников

Нужен Rust (edition 2021):

```
cd host
cargo build --release
copy target\release\soundcloud-rpc.exe ..\dist\soundcloud-rpc.exe
```

Companion работает только на Windows (Discord IPC через named pipes, overlapped I/O через kernel32).

## Тесты

```
cd host
cargo test
```
