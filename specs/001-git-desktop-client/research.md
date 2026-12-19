# Research — CodeLore

Дата: 2026-12-18. Источники: документация разработчиков и реестры пакетов.
Выводы являются решениями проектирования. Производительность приложения подлежит замерам.

## R01. UI-фреймворк

**Decision**: eframe/egui 0.38.1, egui_dock 0.23.0 с serde, egui_extras 0.38.1.
Rust Edition 2024, MSRV 1.95 (минимум egui 0.38.1); зафиксировать проверенную stable
версию Rust не ниже MSRV и Cargo.lock при создании проекта.

**Rationale**: владелец предпочитает скорость, простоту и привычную организацию SmartGit.
Egui позволяет строить плотные табличные интерфейсы с полностью контролируемой отрисовкой.
Поддерживает отдельные системные окна, виртуализацию видимых строк и собственные виджеты.
При использовании egui_dock можно реализовать настраиваемые панели без разработки dock manager.
Отсутствие webview, JS runtime и межпроцессного UI/Backend RPC упрощает развёртывание.
Immediate mode требует дисциплины: логика Git и тяжёлая подготовка данных вне кадра,
минимальная работа для невидимых элементов, репейнт при вводе или событии.

В Main и Log использовать независимые DockState<ModuleId> с компактными заголовками.
Для Log и Conflict Resolution — реальные native viewport через show_viewport_deferred,
с отдельным состоянием окна. Перемещение панелей между областями окна обеспечивает
egui_dock. Сохранение layout — приложение, с проверкой и миграцией схемы.
Панели рисуются через общий ModuleView. Output, Graph, Commit и прочие
используют единые стили, стандартные операции и контекстные меню.

**Alternatives considered**

| Вариант | Сильные стороны | Почему выбран eframe для первой версии |
| --- | --- | --- |
| Iced 0.14 | Rust, state/message architecture, native multi-window | Docking и сложные виртуализированные графы/редакторы потребовали бы больше собственной инфраструктуры. |
| Slint | Декларативный UI, native runtime, стандартный TableView | Custom docking, diff editor и граф требуют дополнительных виджетов; нужно учитывать лицензирование. |
| GPUI | GPU-отрисовка, архитектура для редакторов, поддержка Windows | Вариант перспективен, но конкретная совместимость docking, редактора и сторонних компонентов нуждается в самостоятельном исследовании. |
| Tauri 2 | Системный webview, большой frontend ecosystem | Потребовались бы Rust и браузерный UI, отдельные ресурсы и IPC. Дополнительная сложность при трёх окнах. |
| Qt / WinUI | Зрелый нативный docking/Windows UI | Qt увеличивает объём нативных зависимостей и лицензионную сложность; WinUI привязывает UI к Windows. |

Источники: [eframe 0.38.1](https://docs.rs/crate/eframe/0.38.1),
[egui 0.38.1 / MSRV](https://crates.io/crates/egui/0.38.1),
[egui_dock 0.23.0](https://docs.rs/crate/egui_dock/0.23.0),
[egui viewports](https://docs.rs/egui/latest/egui/viewport/index.html),
[Iced](https://docs.rs/iced/latest/iced/), [Slint TableView](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/standardtableview/),
[Slint FAQ](https://slint.dev/faqs), [GPUI](https://gpui.rs/), [Tauri architecture](https://v2.tauri.app/concept/architecture/).

## R02. Рендерер и производительность интерфейса

**Decision**: eframe с default-features=false, features glow, default_fonts, system_fonts,
clipboard, accesskit. egui_extras с минимальным набором features, egui_dock serde.
В Windows glow использует OpenGL через glutin. При проблемах драйверов или RDP
провести сравнение отдельной сборки wgpu с выбранным Windows backend, например DX12.

**Rationale**: официальные features предусматривают выбор Glow и WGPU. Glow позволяет
уменьшить размер бинарного файла. Точно определить размер или RSS можно только измерением.
Для локализации и Unicode включается запасной шрифт системы, доступность и clipboard
имеют прямое отношение к требованиям редактирования. Не требуется включать сетевые,
WebAssembly, image-loaders, дополнительную инспекцию и экспериментальные features.

Фиксированная высота строк и egui_extras::TableBuilder/body.rows либо ScrollArea::show_rows
для Files, Journal, Graph и Output. Колонки имеют сохранённые ширины и порядок.
Граф раскладывается на рабочих потоках, отрисовываются только видимые ряды и соединения.
Дифф отображает подготовленные rows с синхронной прокруткой и кэшированием геометрии.
Result в редакторе конфликтов — multiline TextEdit с моноширинным шрифтом и собственным
сопоставлением конфликтных фрагментов, стандартным undo/redo и текстовым вводом.
Начально ограничить интерактивное редактирование крупного текстового результата 2 МиБ
и 40 000 строк (порог корректируется измерениями), с целым выбором стороны для крупных/бинарных
конфликтов. Проверить кириллицу, Unicode, IME, DPI 100/125/150/200%, RDP, навигацию клавиатурой.

**Alternatives considered**: always-on wgpu и полный пересчёт каждой таблицы/графа
на каждом кадре. Первый вариант рассматривается при несовместимости Glow.
Второй растёт пропорционально всей истории даже при неизменных данных.

Источники: [eframe feature flags](https://docs.rs/crate/eframe/0.38.1/source/Cargo.toml.orig),
[TableBody::rows](https://docs.rs/egui_extras/latest/egui_extras/struct.TableBody.html),
[egui TextEdit](https://docs.rs/egui/latest/egui/widgets/text_edit/struct.TextEdit.html).

## R03. Git-бэкенд

**Decision**: установленный Git for Windows CLI, один источник Git-состояния.
Минимальная поддерживаемая версия проекта Git 2.43. Проверять наличие и версию git.exe,
позволять указать его абсолютный путь. Использовать актуальный стабильный Git for Windows
для установки/release test, а минимальный — для проверки совместимости.
Текущий установленный в рабочем окружении Git 2.31.1 не соответствует выбранной базовой версии.
Git не входит в пакет CodeLore — решение владельца.

**Rationale**: CLI реализует штатную семантику status, hooks, index, remotes, merge,
rebase, stash, cherry-pick, revert/reset, LFS filters и credential helpers.
Команды можно показывать в Output именно такими, как они запущены. Отдельная Rust-обёртка
выполняет безопасный запуск, чтение результатов и обеспечивает независимость UI.
CLI имеет стоимость запуска процесса в Windows, поэтому команды запускаются пакетно,
при смене состояния и по требованию. Начальная цель — избежать сложной гибридной архитектуры.

| Альтернатива | Плюсы | Ограничения для CodeLore |
| --- | --- | --- |
| git2 / libgit2 | API in-process, экономия запуска процессов, удобное чтение объектов | Нативная C-зависимость, дополнительные зависимости транспорта, отдельные сценарии hooks и auth. Требуется больше паритетных проверок. |
| Gitoxide (gix) | Rust-native, быстрые базовые операции чтения и парсинг | Полный набор сценариев сложных Git-операций и credential helpers требует проверки и дополнительной оркестрации. |
| Гибрид CLI + gix/git2 | Потенциально быстрее чтение | Два источника представления состояния, усложнение инвалидации и поддержания паритета. |

Переоценка по профилированию: если после оптимизации CLI не выполняет SC-002/004/005
и стоимость subprocess/чтения неизменяемых объектов доминирует, рассмотреть
пакетное чтение git cat-file --batch, далее отдельный read-only адаптер gix для
immutable объектов. Изменяющие операции сохраняют Git CLI. До этого gix/git2 не добавлять.

Источники: [Git for Windows](https://git-scm.com/downloads/win),
[Git command manual](https://git-scm.com/docs/git), [git2](https://docs.rs/git2/latest/git2/),
[Gitoxide](https://docs.rs/gix/latest/gix/), [cat-file](https://git-scm.com/docs/git-cat-file).

## R04. Чтение статуса, файлов и истории

**Decision**: porcelain/formats с явными разделителями, бинарно-безопасный парсинг.
Status: porcelain v2, -z, --branch, --show-stash, --untracked-files=all,
с GIT_OPTIONAL_LOCKS=0 для фонового обновления. Git ls-files для каталога всех путей
при первом поиске/счётчике и на инвалидирующих событиях. Git for-each-ref для ссылки/refs,
git stash list с фиксированным format, git log --topo-order для потока истории.
Разрешить HEAD и выбранные refs в OID до запуска потока. Один курсор/поток на запрос,
с ограниченной очередью страниц и отменой при изменении фильтра. Для родительских связей
показывать реальные OID и строить reverse index по поступившим данным.
Lazy metadata и bounded caches отдельно для рабочей версии и неизменяемых объектов.

**Rationale**: формат вывода для человека зависит от локали, quoting и настроек.
Объекты Git и байтовые пути не должны зависеть от локали. Ленивые запросы снижают
число процессов, а пакетная загрузка истории даёт быстрый первый экран.

**Alternatives considered**: refresh из каждой панели, plain status, запрос log
на каждую страницу с произвольным skip. Это повторно читает одно и то же состояние
и может давать противоречивые результаты при изменении refs. Полный eager scan
метаданных и всех diff при открытии слишком дорог.

Источники: [git-status](https://git-scm.com/docs/git-status),
[git-ls-files](https://git-scm.com/docs/git-ls-files), [git-for-each-ref](https://git-scm.com/docs/git-for-each-ref),
[git-log](https://git-scm.com/docs/git-log), [git-diff](https://git-scm.com/docs/git-diff).

## R05. Изменения фрагментов и конфликты

**Decision**: читать штатные патчи Git с отключёнными внешними diff/textconv;
байтовый patch хранить отдельно от отображения. Для Stage hunk — git apply --cached,
Unstage hunk — git apply --cached --reverse, Discard unstaged hunk — git apply --reverse.
Патчи передаются через stdin; выверенные file headers и контекст, актуальный DiffKey,
проверка применимости --check перед запуском. Не поддерживать частичный patch
для rename-only, режимов, binary, неполного или неоднозначного патча. Полнофайловые действия
доступны там, где Git их поддерживает.

Конфликт читать через git ls-files -u -z, затем git cat-file по однозначному OID
каждой стадии. Отдельно восстанавливать видимые конфликтные фрагменты из Result
и проставлять связь с реальным источником. Для merge/rebase различать контекст стадий.
Detect operation: git rev-parse --git-path для MERGE_HEAD, CHERRY_PICK_HEAD, REVERT_HEAD,
rebase-merge/rebase-apply и sequencer; объединять с unmerged status. В Save проверять
версию рабочего файла/индекса, запись атомарная при поддержке файловой системы.
Mark Resolved запускает Git add/rm для конкретного подтверждённого файла.

**Rationale**: Git проверяет preimage и область изменения, сохраняет особенности
индекса, EOL и config. Системный lock предотвращает конфликт в Git между процессами,
а клиент проверяет свой токен для устаревшего выбора. Между проверкой и системной
записью возможна внешняя гонка, поэтому требуется обработка отказа и повторное чтение.
Ручное редактирование байтов Git-индекса дублировало бы сложную логику.

**Alternatives considered**: git apply --3way/--reject для destructive hunk действий
может неожиданно создать конфликт или частично применить patch. Ручное копирование
версий из HEAD для unstage затрагивает лишние изменения.

Источники: [git-apply](https://git-scm.com/docs/git-apply), [git-diff](https://git-scm.com/docs/git-diff),
[git-rev-parse](https://git-scm.com/docs/git-rev-parse), [git-ls-files](https://git-scm.com/docs/git-ls-files).

## R06. Фоновая работа, наблюдение и аутентификация

**Decision**: std::process::Command с аргументами и cwd, два независимых читателя
stdout/stderr, bounded очереди запросов/вывода и ограниченный worker pool.
Каналы crossbeam-channel или std sync_channel (выбор crossbeam-channel для select
и bounded). Все команды запускаются с закрытым stdin либо явно переданными данными.
Для возможности отмены в Windows платформа использует Job Object для контролируемого
дерева процесса и отдельно проверяет дочерние процессы GCM/SSH. Если отмена
подтверждена, прекращается команда, затем обновляется репозиторий.
Операции с внешними editors запускаются с управляемым редактором/параметрами
неинтерактивного режима только там, где это соответствует явно выбранному действию.
Не отключать hooks и credential helpers.

Notify 9.0.0 (ReadDirectoryChangesW на Windows) наблюдает активные рабочие деревья
и реально разрешённые metadata directories. Coalesce событий 200–350 мс,
refresh при возврате фокуса, после операций и вручную. Watcher лишь сигнал, а Git
подтверждает состояние. При потере событий или переезде каталога повторное наблюдение
и принудительное обновление. Не следить рекурсивно за всеми неактивными репозиториями.

HTTPS через существующий credential helper (GCM) и SSH через существующее
ssh-состояние. GIT_TERMINAL_PROMPT=0 для исключения зависания консоли,
специальный askpass bridge для недоступного интерактива с защищённым IPC
и отдельным UI запросом. Передача секрета через stdin/anonymous pipe/закрытый
именованный канал; секрет не является argv и не сохраняется. Учётная запись
SSH/HTTPS уже настроена — клиент может использовать её без ввода credentials.
Вывод проходит контекстное маскирование известных секретов и credential URLs
до передачи в модель/clipboard. Credential helper может иметь свой внешний GUI.

**Alternatives considered**: многопоточный runtime Tokio только ради subprocess
и poll. Нагрузка проекта состоит из ограниченного числа реальных процессов;
std workers и каналы достаточно просты. При необходимости глобальной async I/O
потребуется измеримое обоснование. Постоянный опрос всех папок раз в секунду
даёт лишнюю нагрузку на диск, event driven + focus/manual refresh предпочтителен.

Источники: [std::process::Command](https://doc.rust-lang.org/std/process/struct.Command.html),
[notify](https://docs.rs/notify/latest/notify/), [Git credentials](https://git-scm.com/docs/gitcredentials),
[GCM](https://github.com/git-ecosystem/git-credential-manager),
[Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects).

## R07. Конфигурация и поставка

**Decision**: один пакет Cargo с библиотекой core и desktop binary; в памяти
Arc-снимки через worker events. Настройки JSON через serde/serde_json,
directories для путей профиля, tempfile для временных файлов и тестовых репозиториев.
Классифицированные ошибки через thiserror; обычный Instant для замеров, SHA-256
через sha2 для content token и OS-specific paths/replace в небольшом platform модуле.
File dialogs через rfd, Windows с native dialog API.
Сборка x86_64-pc-windows-msvc, standalone приложение + документация/лицензии;
Git устанавливается пользователем. В первой фазе разработки закрепить Cargo.lock
и доказать сборку с выбранными feature flags и MSRV.

**Rationale**: клиенту не нужна БД: отдалённые и исторические данные восстанавливаются
из Git, настройки небольшие, JSON проще диагностировать и мигрировать.
Для safe replace на Windows использовать поддерживаемую атомарную замену файла
в том же каталоге (с сохранением backup предыдущего валидного документа).
Platform-specific code для Job Object и поиска Git изолировать от доменной логики;
renderer и platform backend переносимы.

**Alternatives considered**: SQLite/локальный кэш истории на диске, отдельный
Git-бэкенд процесс, bundled Git. Каждое усложнило бы поставку или инвалидацию.
Для выбранной Windows-first схемы достаточно файла настроек, bounded in-memory cache,
и установленного Git for Windows. Пакет не зависит от Python/Node в runtime.

Источники: [directories::ProjectDirs](https://docs.rs/directories/latest/directories/struct.ProjectDirs.html),
[serde](https://serde.rs/), [Rust installation](https://rust-lang.org/tools/install/),
[rfd](https://docs.rs/rfd/latest/rfd/).

## Итог

Выбраны технологии, ограничения API и схема интеграции. Открытых архитектурных
решений для первой итерации нет. Совместимость конкретных версий и показатели
SC проверяются при bootstrap/реализации, а не считаются достигнутыми по документации.

## Проверка начальной реализации (2026-12-18)

Сборка eframe/egui 0.38.1, egui_dock 0.23.0 и Glow успешна на Windows x64
с Rust 1.100.1, MSVC Build Tools 2022 и Git 2.56.0.windows.4. Main и отдельный
Log отобразились в нативных окнах с временным репозиторием. Исправлены пропорции
начального layout. DockState до первого кадра содержит бесконечные значения
геометрии, поэтому его payload хранится в JSON-профиле как RON-строка.
Round-trip шести панелей проверен тестом. Исходная поставка остаётся компактной.

На 20 запусках release с чистыми профилями p95 первого кадра составил 319 мс,
EXE 9.6 МиБ, рабочий набор 72.1–78.5 МиБ, private memory 65.7–76.7 МиБ.
Это предварительный замер запуска без открытого нагрузочного репозитория.
Проверка SC-001 на полном fixture, DPI 100–200%, IME и RDP ещё предстоит.

Отдельный тест refresh на fixture 20 000 файлов, 200 изменённых, 50 веток и
50 000 коммитов выполнен в release: p95 1022 мс из двадцати измерений.
Порог 2 секунды для чтения на этом fixture достигнут на уровне бэкенда.
