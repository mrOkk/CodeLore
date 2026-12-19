# Implementation Plan: CodeLore — настольный Git-клиент

**Branch**: 001-git-desktop-client (идентификатор Spec Kit, Git-ветка ещё не создана) |
**Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)

## Summary

CodeLore — легковесный desktop-клиент Git для Windows с Main и Log из настраиваемых
модулей, ортогональными представлениями staged/unstaged, потоковым графом истории,
трёхпанельным редактором конфликтов и поддержкой сложных Git-операций.
Первый релиз полностью работает над локальными репозиториями и стандартными remotes.

Выбор: Rust + egui/eframe (Glow) + egui_dock + egui_extras. Бэкенд использует
установленный Git for Windows через безопасную Rust-обёртку. Это решение
согласовано с предпочтением владельца компактной поставки и простого, быстрого UI
с организацией, знакомой по SmartGit. Linux/macOS учитываются в границах платформы,
их выпуск позже. Подробные альтернативы и источники в [research.md](research.md).

## Technical Context

| Аспект | Решение |
| --- | --- |
| Language/Version | Rust stable ≥ 1.95, Edition 2024, target x86_64-pc-windows-msvc. Проверенный toolchain и Cargo.lock фиксируются при bootstrap. |
| UI | eframe/egui 0.38.1 с Glow, default_fonts, system_fonts, clipboard, accesskit. egui_dock 0.23.0 с serde, egui_extras 0.38.1 для виртуализированных таблиц. |
| Git | Установленный Git for Windows ≥ 2.43, тесты на минимальной версии и актуальном стабильном релизе. Выбор executable настраивается. |
| Concurrency | std::thread/process, crossbeam-channel 0.5, bounded queues, limited worker pool. |
| FS/persistence | notify 9, directories 6, serde 1, serde_json 1, tempfile 3, sha2 0.10, thiserror 2, rfd 0.18, windows-sys (необходимые Windows API). Уточнить совместимость транзитивных версий и features при bootstrap. |
| Storage | Малые JSON-настройки в профиле Windows, атомарная замена + backup. Статус/история/диффы — bounded in-memory caches. Git управляет репозиторием. |
| Testing | cargo test, clippy, fmt, реальные временные репозитории, локальные bare remotes, UI state tests + ручные native acceptance, performance harness. |
| Target Platform | Windows 10/11 x64, без WSL, системный Git. Нативная сборка. |
| Project Type | Один Cargo project: desktop executable + библиотека core, отдельный небольшой режим/helper для askpass. |
| Performance Goals | SC-001–005/011: cold launch p95 ≤3 s, idle memory ≤250 MB, status ≤2 s, search ≤200 ms, реакция input ≤100 ms, Graph first page ≤2 s. |
| Constraints | Offline local workflows, no blocking UI, пользовательский Git, стандартные hooks/credentials, no bundled Git, bounded caches and output. Цель размера standalone release EXE ≤25 MiB без Git и debug symbols (инженерная предварительная цель). |
| Scale/Scope | 20k tracked files, 200 changed, 50 branches, 50k commits в контрольном репозитории; несколько репозиториев, три типа окон, 86 FR. |
| Distribution | ZIP portable с EXE, license notices и инструкцией. Графический установщик можно добавить при необходимости позже. |

Этап проектирования не включает установку/сборку toolchain. В текущем окружении
Rust/cargo не обнаружены в PATH, Git 2.31.1.windows.1. До реализации потребуется
Rustup + MSVC C++ Build Tools и обновление Git for Windows до принятой версии.

## Constitution Check

*GATE: проверен до исследовательской фазы и повторно после проектирования.*

| Принцип | Решение на входе | Проверка после Phase 1 |
| --- | --- | --- |
| I. Легковесность и Rust | Rust desktop, измеряемая нагрузка, GTK/web runtime не требуется | PASS — выбор eframe, bounded cache/worker, benchmark gates и план поставки. |
| II. Предсказуемая работа с Git | Git-состояние единственный источник истины, явный scope | PASS — Git CLI, типизированные команды, repo+version, проверки stale и confirmation, real-repo tests. |
| III. Модульный интерфейс | Независимые модули Main/Log | PASS — DockState с сохранением, native окна, контракты и изолированный context каждого окна. |
| IV. Прозрачность и гранулярность | Commands Output, частичные изменения, ошибки | PASS — redacted operation stream, patch check, conflict state machine и безопасный scope. |
| V. Удобство ежедневной работы | Быстрые действия, собственный визуальный стиль, RnB/Graph | PASS — registry действий, виртуализированные таблицы, Graph branch selection, удобная конфигурация тулбара. |
| Разработка и проверка | Тестируемые сценарии, зависимости, измерения | PASS — к каждому этапу привязаны FR/SC; quickstart и тестовый контракт. |

Нарушений и исключений нет. PASS оценивает дизайн и предусмотренные проверки.
Фактическое выполнение требований определяется тестами реализации.

## Project Structure

### Documentation (this feature)

```text
specs/001-git-desktop-client/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── contracts/
│   ├── ui.md
│   └── git.md
├── quickstart.md
├── checklists/requirements.md
└── tasks.md                 # создаётся последующим $speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml
Cargo.lock
rust-toolchain.toml
src/
├── main.rs                  # запуск приложения/askpass mode
├── lib.rs                   # доменная и прикладная логика
├── app/                     # controller, routing, worker messages, selection, actions
├── domain/                  # модели, IDs, status, errors, history, diff, conflict
├── git/
│   ├── executable.rs        # поиск, проверка версии
│   ├── runner.rs            # process, streaming, cancellation, credentials
│   ├── repository.rs        # discover/refs/status/files/stash
│   ├── history.rs
│   ├── diff.rs
│   ├── operations.rs
│   ├── conflict.rs
│   └── parsers.rs           # машинный вывод; деление при росте
├── persistence/             # preferences JSON, layout schema, drafts
├── platform/                # watcher, file dialogs, atomic replace, Win job/IPC
├── ui/
│   ├── shell/               # Main, Log, Conflict native viewports
│   ├── docking.rs
│   ├── toolbar.rs
│   ├── theme.rs
│   ├── modules/             # rnb, files, changes, journal, commit_info, commit, output, graph
│   └── conflict_editor.rs
└── history_graph/           # topology → rows and lanes; no egui
tests/
├── fixtures/
├── git_integration.rs
├── mutation_integration.rs
├── conflict_integration.rs
├── controller_integration.rs
└── persistence_integration.rs
benches/
└── scenarios.rs             # release-mode scenario runner
```

**Structure Decision**: Один Cargo package, без микросервисов и runtime-IPC между UI и core.
src/lib.rs остаётся доступной для тестов. Только askpass как ограниченный вспомогательный
режим процесса, требующий интеграции с Git. Модули имеют ясное владение данными;
дополнительное деление файлов проводится, если оно упрощает чтение.

## Architecture and data flow

```mermaid
flowchart TB
    A[Main / Log / Conflict native viewports]
    B[Action registry + app controller]
    C[Repository store / immutable snapshots]
    D[Bounded read and mutation workers]
    E[GitRunner / typed commands]
    F[Installed Git for Windows]
    G[Working tree / index / refs / remote]
    H[Filesystem watcher]
    I[Preferences JSON / drafts]
    J[Safe Output event buffer]
    A -->|Query or Intent| B
    B --> C
    B -->|Request| D
    D --> E
    E --> F
    F --> G
    E --> J
    J --> B
    D -->|Result, repo_id, request_id| C
    C --> A
    H -->|Invalidate| B
    G --> H
    A --> I
```

1. Презентационный слой строит только текущий frame и отправляет типизированные
   Query/Intent. Переиспользуемые модули не запускают Git сами.
2. App controller хранит независимые контексты окон, диспетчеризует операции,
   обеспечивает привязку к repo_id и проверяемому target. Один action registry
   обслуживает Toolbar, контекстные меню и shortcuts.
3. Repository store публикует Arc<RepositorySnapshot> с поколением обновления;
   результаты запроса несут request_id и repo_id. Старый ответ не переключает активный
   контекст. Immutable результаты можно переиспользовать, worktree кэши инвалидируются.
4. Worker pool выполняет subprocess, file I/O, парсинг/раскладку истории и подготовку diff.
   Очереди ограничены. Изменяющая операция сериализуется на common_git_dir, приоритетные
   запросы UI не застревают за длинным background history.
5. GitRunner преобразует типизированную команду в argv, запускает проверенный Git,
   ведёт безопасный поток Output и завершает операцию с перечитанным состоянием.
6. Watcher коалесцирует сигналы, controller запрашивает свежий snapshot. При смене фокуса,
   завершении Git-операции и ручном refresh выполняется актуальная проверка.
7. Настройки записываются с debounce через persistence worker. Последняя валидная
   конфигурация сохраняется атомарно. При ошибке показывается warning и применяется fallback.

### UI design decisions

Начальный layout описан в [contracts/ui.md](contracts/ui.md). Main: компактный toolbar
верхнего уровня, RnB слева, Files/Journal в основной области, Changes справа,
Commit/Output внизу. Log: Graph выше Commit Info, Files и Changes. Conflict: Ours/Result/Theirs.
Каждая панель с header, а свойства pane могут изменяться через docking.
Стандартная светлая/тёмная палитра, единая типографика и семантические маркеры Git,
необходимые для плотной таблицы. Темы реализуются простыми токенами egui Style.
Все три окна — native viewports, без браузерного компонента.

### Git design decisions

Полное описание форматов и команд в [contracts/git.md](contracts/git.md).
Никаких ручных правок индекса. Парсинг status v2 -z, явные OID/ref formats, git apply
для гранулярного staging/unstaging/discard. Стадии конфликтов берутся из индекса.
Сетевые операции используют существующую Git-конфигурацию credentials/SSH,
askpass для интерактивного сценария. Output хранит redacted команды, результаты,
статус каждого этапа многосоставной операции.

### Performance and resource budgets

| Область | Первоначальное техническое средство | Проверка |
| --- | --- | --- |
| Idle / startup | Lazy Git discovery и загрузка репозитория в worker, Glow, компактная схема настроек | SC-001: замер до первого интерактивного кадра и private working set + commit size. |
| Render | Render-on-demand, fixed row height, clipped range, независимые repaint | SC-004/011: p95 latency UI, замер frame time во время history/network. |
| Status/files | Один общий status per refresh, debounce 200–350 ms, каталог путей один раз на generation, lazy metadata | SC-002–003: готовый status и поиск. |
| History | Streaming log: первая партия ≥100, следующие 256–1024 записей; начальное ограничение 100k cached rows и 48 MiB history data | SC-005: первая страница и изменение branch filters; при pressure — отмена/eviction по контексту. |
| Diff | Lazy query по selected file; кэш с лимитом 32 MiB на процесс; большие диффы загружаются по требованию и ограничиваются с признаком неполноты | SC-004: 100 KiB file diff ≤500 ms. |
| Output | Bounded 8 MiB global journal, 1 MiB на операцию и поток машинных данных независимо от журнала; cap с visible truncation | SC-010/012: ошибка, безопасный вывод, предел памяти. |
| Concurrent processes | До 4 read workers, mutation excl. per common_git_dir; очереди ограничены, история producer с backpressure | SC-011: responsive during long operations. |
| Config | debounce persistence, атомарная запись, fallback | SC-008: 20 рестартов. |

Размеры кэша — начальные лимиты и предмет замера, их изменение не должно ухудшать FR.
Ограничения видимого окна не ограничивают доступную историю: большая история
просматривается по мере продвижения курсора с явным состоянием загрузки.
При измерении SC-001 фиксировать холодный запуск и набор открытых окон, RSS и private
memory, не скрывать стоимость отдельных Git-процессов — пик процесса и дерева
приложения измеряется отдельно. Если цель не пройдена, profile release, проверить
Git process overhead, font/cache, graph layout and renderer. Переход на hybrid read
backend только по измеренному узкому месту и тестам паритета.

### Reliability and failure handling

- Git scopes и destructive confirmation сохраняются в immutable OperationSpec.
  Проверка состояния перед записью и после завершения не подменяет штатные Git locks.
- Запросы могут завершаться в другом порядке; query results применяются только
  к совпадающему контексту и поколению.
- Отмена процесса не подразумевает rollback. Refresh всегда выполняется,
  Abort предоставляется отдельно в состоянии незавершённой операции.
- Несохранённый конфликтный Result и commit message защищены от смены контекста.
  Исторические данные при модификации рабочего дерева остаются привязаны к OID.
- Парольные данные проходят маскирование до создания пользовательского Output,
  auth tokens не сохраняются filesystem settings.
- Существующие hooks и credential providers Git не отключаются. При невозможности
  выполнить интерактивный запрос выводится причина и доступное действие.

## Implementation sequence

Ниже порядок инкрементов для последующего разбиения через $speckit-tasks.
Каждый инкремент завершается запускаемой сборкой и проверкой собственных сценариев.

| Инкремент | Содержание | FR/SC / контрольная точка |
| --- | --- | --- |
| 0. Foundation + spikes | Setup Rust/Git, pinned deps, пустой native Main, native child Viewport, DockState, минимальная virtual table, runner, performance instrumentation. Glow vs WGPU только при несовместимости или измеренной необходимости. | Базовые сборка/запуск/MSRV, Unicode/clipboard/DPI/RDP, idle footprint, первый запуск; проверка выбранного стека до полного UI. |
| 1. Core and Main | Git discovery, repo identity, prefs, worker events, status/refs/catalog, RnB, Files, окна и default docking, безопасный Output, refresh. | FR-001–026, FR-079–086; US1, начальная SC-001–003. |
| 2. Local changes | Working/staged diff, unified/side-by-side, file/hunk Stage/Unstage/Discard, stale detection, commit drafts, Commit. | FR-027–034, FR-048–050, FR-058–062; US2/US3; SC-004/006. |
| 3. History & Log | Journal, CommitInfo, streamed graph, branch toggles, historical Files/Changes, native Log, branch/tag/clone/init. | FR-009–016, FR-035–044, FR-054; US4; SC-005. |
| 4. Remote & stash | GCM/SSH and askpass, Pull/Fetch/Fetch All/Push, Commit & Push, save/apply/drop stash, output, interruption handling. | FR-051–057, FR-062, FR-079–085; US3/US5; SC-010/011/012. |
| 5. Advanced & conflicts | Merge/Rebase/Cherry-Pick/Revert/Reset, state detection, three-panel conflict, mark resolved, Continue/Skip/Abort. | FR-063–078; US5/US6; SC-006/007. |
| 6. Personalization & release | Toolbar editor, persistence migrations, reset layouts/columns, full error state and E2E, accessibility, performance and standalone ZIP. | FR-003–008, FR-022–023, FR-045–047; US7/US8; полный SC-001–012. |

Базовые свойства UI и регистрации действий создаются на ранних этапах, поэтому
добавление команд в последующих инкрементах переиспользует существующие интерфейсы.
Тесты correctness для каждого mutation входят в соответствующий инкремент.
P1 и P2 из spec обязательны для релиза, приоритет определяет порядок реализации.

## Testing and release gates

- Unit: машинные форматы Git (NUL, paths, rename, conflicted), OID/Ref, graph lanes,
  diff token/patch, ActionContext, layout validation, error redaction.
- Integration: реальные Git fixture repositories, с проверкой команды и фактического
  состояния refs/index/worktree, включая hook rejection, empty repo, detached,
  unborn HEAD, partial stage, merge-parent, stale diff и внешний refresh.
- UI/controller: ввод событий и результатов вне порядка, смена окон/репозитория,
  сохранение и восстановление layout, корректная разрешённость actions.
- Native E2E: [quickstart.md](quickstart.md) с проверками всех US/SC, системные окна
  на Windows, клавиатура, кириллица и clipboard. Ошибки и credential секреты на фиктивном
  тестовом Git окружении, без пользовательских credentials.
- Performance: сценарии из Quickstart в release сборке, 20 холодных запусков,
  контролируемая история/файлы, p95 latency, process memory, размер файла.
  Вместо предположения о производительности использовать записанные результаты.

Ограничения и подтверждённые риски: Glow может не работать с отдельными драйверами/RDP,
eframe TextEdit не является специализированным виртуализированным редактором кода,
частые процессы Git могут увеличить p95 на Windows. Проверки инкремента 0 и первые
сценарии больших файлов/графов позволяют обнаружить эти ограничения до релиза.
Обновление Git и Rust — обязательная среда разработки, приложение проверяет Git
как внешнюю зависимость.

## Phase 0 and Phase 1 outputs

- [Research](research.md) — сравнительный выбор, форматы Git, dependencies.
- [Data model](data-model.md) — IDs, snapshots, entities, validation/state transitions.
- [UI contract](contracts/ui.md) — окна, маршрутизация и доступность действий.
- [Git contract](contracts/git.md) — Query/Operation formats, auth, errors.
- [Quickstart](quickstart.md) — воспроизводимые проверки.

## Complexity Tracking

Необходимые исключения из конституции отсутствуют. Дополнительные бэкенды, база данных
и отдельный UI-процесс не входят в начальный дизайн.
