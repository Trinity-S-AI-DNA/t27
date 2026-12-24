# Отчёт: T27 OS v0.3.0 на iPad — измеренные факты

## Релиз v0.3.0 (к canoniчному репозиторию Trinity-S-AI-DNA/t27os)

| Поле | Значение |
|---|---|
| Release id | 487916682 |
| Тег | v0.3.0 |
| Опубликован | 2026-12-18T13:13:57Z |
| Платформа | только macOS (Mach-O arm64) |
| LSMinimumSystemVersion | 11.0 |
| Bundle id | ai.t27.os |
| Окно | 960×540, TRINITY S3AI |
| iPad-артефакт в релизе | отсутствует |

## Верификация ассетов (SHA256 совпали с манифестом t27os-release.t27)

| Asset | Размер | SHA256 |
|---|---|---|
| T27OS-0.3.0.zip | 765 510 Б | e0563377ccd02362f7444d8d911bac1902e1148fe761f81e0d1484d75c26c25e |
| t27os-pty | 239 376 Б | a756bdf7f582bf4b0fb907e4fbc1034028d5caa679bc583478d501971e1a511c |
| t27os-release.t27 | 1 195 Б | 6f625f18164799fe5599c5f3f3c54fb363a88cd04786273f75f26ff9583bb71f |

Внутри zip: `T27OS.app/Contents/MacOS/T27OS` (1 726 032 Б, Mach-O arm64), `AppIcon.icns`, `Info.plist` (889 Б), `t27os-pty`. Локальные копии: `/Users/playom/t27/`.

## T27 OS для iPad — T27OSiPad (queen-ios)

| Поле | Значение |
|---|---|
| Источник | `/Users/playom/trinity/apps/queen-ios/` (Swift, 6 файлов) |
| Bundle id | ai.t27.os.ipad |
| Дисплейное имя | T27OSiPad |
| Версия | 1.0 |
| Мин. iOS | 17.0 |
| Готовый бандл | `/Users/playom/T27OSiPad.app` (iOS arm64, Apple Development подпись) |
| Собрано из исходников swiftc под iphonesimulator | `trinity-ios` 359 504 Б, SHA256 `9cbccaad…` |

## Снимок с iPad-симулятора

Устройство: iPad Pro 11-inch (M4), UDID `D1D4C510-30FA-4804-B93E-BF32D5918B8C` (Booted)

| Параметр | Значение |
|---|---|
| Команда | `xcrun simctl io <udid> screenshot` (не требует Screen Recording) |
| Файл | `evidence/ipad-build/T27OSiPad-sim.png` |
| Разрешение | 1668×2420 px |
| SHA256 | `af3533bf73bc4063465e7d63cd7059f4a26c155ae3f12eae06a4888607` |
| Приложение запущено | `trinity-ios`, pid 15645, bundle `ai.t27.os.ipad` |

## Измеренный вывод о 27 лепестках

В iOS-источнике `Sources/trinity-ios/ChatPetal_iOS.swift`: `rawBlocks` содержит **1 блок из 4 вершин** (не 27). Геометрия `PetalCData`: `svgWidth 596`, `svgHeight 526`, `fitScale 0.63`, цвет `realmColor` (золотистый). 27-лепестковая геометрия в checkout отсутствует:
- `specs/os/petals/chat_petal.t27` — не найдено в дереве, в истории git и на remote main (HTTP 404)
- `specs/queen/lotus.t27` — не найдено

На скриншоте симулятора 4 006 ярких пикселей (сетка панели), пересечение с реконструкцией одной заглушки-блока = 0 → на экране рендерится панель, а не 27 лепестков.

## Блокировки (требуют решения владельца)

1. **macOS-скриншот v0.3.0** — `screencapture` возвращает «could not create image from display»; `cua.getCapabilities()` → `screenRecording: false`, `accessibility: false`. Нужно GO владельца на Screen Recording/Accessibility в System Settings, либо скриншот от владельца вручную.
2. **Физический iPad** (UDID `34719D97-D00F-517A-A70A-006485AEB2FE`, iPad Pro 12.9" 2nd gen, iOS 17.7.11) — `devicectl` → «The device disconnected immediately after connecting (CoreDeviceError 4000)». Список приложений, установка и скриншот недоступны.
3. **Диск** — свободно 780 Mi (2.7 GiB ранее), правило 1 (<10 GB = стоп) нарушено. Запись разрешена только в `evidence/`. Очистка вне `~/t27` (кандидаты: `~/Library/Application Support` 10G, `~/Library/Developer/CoreSimulator` 385MB, `999-multibots-telegraf` 11G, `good-time-agency` 6.3G) требует явного GO владельца (правило 7).

## Вывод (только измеренное)

Релиз T27 OS v0.3.0 (id 487916682) — только macOS, MIN_MACOS 11.0, ассеты SHA256 сверены, окно 960×540 TRINITY S3AI. Сборки iPad в релизе нет. Настоящий T27 OS для iPad — `queen-ios` / `T27OSiPad` (`ai.t27.os.ipad`), iOS 17, собран из исходников swiftc под iphonesimulator, запущен в симуляторе со снимком 1668×2420. 27-лепестковая геометрия в исходниках отсутствует (1 блок из 4 вершин), спеки `chat_petal.t27` / `lotus.t27` не найдены. Упомянуты: CoreDeviceError 4000 и 780 Mi свободного места.

Никаких ссылок на «пульт» — отчёт содержит только T27 OS v0.3.0 (ai.t27.os) и T27OSiPad.