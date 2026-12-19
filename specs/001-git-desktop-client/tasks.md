---

description: "Dependency-ordered implementation tasks for CodeLore"
---

# Tasks: CodeLore — настольный Git-клиент

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [UI contract](contracts/ui.md), [Git contract](contracts/git.md), [quickstart.md](quickstart.md), [constitution](../../.specify/memory/constitution.md).

**Prerequisites**: согласованный Windows-first дизайн, Git CLI и Rust/egui. Установку toolchain и проверку внешнего Git выполнить на первом этапе.

**Tests**: обязательны проверки фактического состояния Git, пользовательских сценариев и требований SC согласно спецификации и конституции. В каждой истории сначала сформулировать проверяемые expectations и тесты, затем реализовать функцию и выполнить проверки на временных репозиториях. Применять baseline Git вместо реальных пользовательских репозиториев.

**Organization**: задачи сгруппированы по восьми историям в порядке P1 → P2. Все восемь историй входят в первый релиз. Общие компоненты реализуются по принципу раннего переиспользования.

## Format: `[ID] [P?] [Story] Description`

- **[P]** означает возможность параллельного выполнения в явно указанной группе после завершения её prerequisites. Интеграцию общих module exports осуществляет последующая последовательная задача.
- **[US1]–[US8]** соответствуют User Story в spec.md. В setup/foundation/polish метка истории отсутствует.
- FR и SC ссылаются на конкретные требования spec.md. Поля из data-model.md имеют ссылки на соответствующий раздел и каноническое имя.
- Пути исходников в backtick относительны корню репозитория, создаются либо изменяются в ходе реализации. Ссылки на документы относительны feature directory.

## Path Conventions

Один Cargo package в корне. Домен и app/backend в `src/domain/`, `src/app/`, `src/git/`. Egui в `src/ui/`, платформенная интеграция в `src/platform/`, настройки в `src/persistence/`, граф в `src/history_graph/`. Integration tests в `tests/`, измерения в `benches/`.

---

## Phase 1: Setup (Shared Infrastructure)

**Goal** — Подготовить воспроизводимую нативную сборку и минимальные проверки выбранного стека.

**Independent Test** — На Windows сборка и запуск пустого Main с отдельным native viewport и таблицей не требуют браузера. Зависимости проверены.

- [X] T001 Подготовить Windows x64 MSVC SDK/Build Tools, Rustup stable ≥1.95 и Git for Windows ≥2.43 по `specs/001-git-desktop-client/quickstart.md`. Проверить версии. Закрепить toolchain и target в `rust-toolchain.toml` (Git 2.31.1 из исходной среды обновить при реализации).
- [X] T002 Инициализировать один Cargo package `codelore` (Edition 2024) с `src/lib.rs`, `src/main.rs` и закреплёнными версиями eframe/egui, egui_dock, egui_extras, crossbeam-channel, notify, directories, serde/serde_json, tempfile, sha2, thiserror, rfd, Windows API из плана в `Cargo.toml` и `Cargo.lock`. Применить минимальные feature flags и проверить `cargo tree`.
- [X] T003 Проверить `cargo build --locked`, `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings` на `Cargo.toml`, настроить release profile с проверкой размера и скорости. Добавить `.gitignore` для Cargo target и временных fixtures.
- [X] T004 Создать минимальный eframe Main и отдельный native viewport через deferred viewport API, с Glow, clipboard, системными шрифтами и AccessKit в `src/main.rs`, `src/ui/shell/main.rs`, `src/ui/shell/mod.rs`.
- [ ] T005 Проверить на прототипе docking, сохранение layout и таблицу с 20 000 виртуальными строками в `src/ui/docking.rs`. Проверить DPI, RDP, Unicode, IME, clipboard. Сравнивать отдельную WGPU-сборку только при выявленной несовместимости/узком месте, зафиксировать результат в `specs/001-git-desktop-client/research.md`.
- [X] T006 [P] Добавить измерение cold launch до первого interactive frame и idle private/working-set memory, размер release EXE в `benches/scenarios.rs`. Сохранить baseline и окружение в `specs/001-git-desktop-client/quickstart.md` (SC-001, инженерный ориентир ≤25 MiB).
- [X] T007 [P] Создать общие временные Git fixtures, локальный bare remote, безопасные тестовые настройки author/credentials и функции сверки refs/index/worktree в `tests/fixtures/mod.rs`. Обеспечить отдельный временный каталог для каждого сценария и совместимость Git 2.43+.

**Checkpoint**: На Windows сборка и запуск пустого Main с отдельным native viewport и таблицей не требуют браузера. Зависимости проверены.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Goal** — Общая доменная модель, безопасный Git Runner, очереди и контроллер, настройки, модульный UI.

**Independent Test** — Тесты запуска Git без shell, stale событий, serial mutation, redaction и persistence проходят. Пробный Main получает типизированное событие из worker.

- [X] T008 Определить `RepositoryId`, `RepoPath`, `ObjectId`, `RefName`, `WindowId`, `SnapshotVersion`, `RequestId`, `OperationId` в `src/domain/ids.rs` и экспортировать в `src/domain/mod.rs`. Реализовать канонические ограничения типов по определениям `data-model.md` §1. Согласовать сериализацию ObjectId и устойчивую идентичность FileEntry.path/RefName. Validate no path escape, SHA-1/SHA-256 по `data-model.md` §1.
- [X] T009 Создать классификацию ошибок с пользовательским действием и safe excerpt в `src/domain/errors.rs` по `contracts/git.md` §6. Включить missing Git, stale, auth, conflicts, unsupported diff, locked index и cancelled (FR-085).
- [X] T010 [P] Определить `GitOperation` и `OutputEntry` в `src/domain/operation.rs` с типизированным immutable scope, статусами и отдельными этапами. Применить `data-model.md` §8 (`GitOperation.operation_id`, `GitOperation.repo_id`, `GitOperation.kind`, `GitOperation.arguments`, `GitOperation.cwd`, `GitOperation.scope`, `GitOperation.requested_at`, `GitOperation.started_at`, `GitOperation.finished_at`, `GitOperation.status`, `GitOperation.exit_code`, `GitOperation.stage_results`, `GitOperation.error`, `GitOperation.safe_output`, `OutputEntry.operation_id`, `OutputEntry.repo_id`, `OutputEntry.timestamp`, `OutputEntry.stream`, `OutputEntry.redacted_text`, `OutputEntry.completion`).
- [X] T011 [P] Задать `RepositoryRecord`, `RepositorySnapshot`, `Remotes`, `Refs`, `StashEntry`, `ActiveOperation` в `src/domain/repository.rs` по `data-model.md` §2 (`RepositoryRecord.id`, `RepositoryRecord.display_name`, `RepositoryRecord.last_opened_at`, `RepositoryRecord.worktree_path`, `RepositoryRecord.git_dir`, `RepositoryRecord.common_git_dir`, `RepositoryRecord.availability`, `RepositoryRecord.pull_strategy`, `RepositoryRecord.preferred_remote`, `RepositorySnapshot.repo_id`, `RepositorySnapshot.version`, `RepositorySnapshot.head`, `RepositorySnapshot.upstream`, `RepositorySnapshot.remotes`, `RepositorySnapshot.refs`, `RepositorySnapshot.stashes`, `RepositorySnapshot.status_summary`, `RepositorySnapshot.active_operation`, `RepositorySnapshot.refresh_state`, `RepositorySnapshot.captured_at`, `Remotes.URL`, `Remotes.name`, `Remotes.fetch/push capability`, `Refs.kind`, `Refs.full_name`, `Refs.target_oid`, `Refs.peeled_oid`, `Refs.upstream`, `StashEntry.repo_id`, `StashEntry.object_id`, `StashEntry.ref selector`, `StashEntry.subject`, `StashEntry.timestamp`, `ActiveOperation.unmerged entries`, `ActiveOperation.continuation/skip/abort capabilities`, `ActiveOperation.messages`, `ActiveOperation.operation identifier`).
- [X] T012 [P] Определить `PreferencesDocument`, `CommitDraft`, стабильные IDs модулей/действий/столбцов и schema defaults в `src/persistence/model.rs` по `data-model.md` §6 (`PreferencesDocument.schema_version`, `PreferencesDocument.repositories`, `PreferencesDocument.last_active_repository_id`, `PreferencesDocument.window_geometry`, `PreferencesDocument.MainLayout`, `PreferencesDocument.LogLayout`, `PreferencesDocument.table_preferences`, `PreferencesDocument.toolbar_layout`, `PreferencesDocument.theme`, `PreferencesDocument.selected Git executable path`, `PreferencesDocument.commit_drafts`, `CommitDraft.repository_id`, `CommitDraft.message`, `CommitDraft.modified_at`, `MainLayout.ratio`, `MainLayout.module IDs`, `LogLayout.ratio`, `LogLayout.module IDs`, `TablePreferences.column ID`, `TablePreferences.order`, `TablePreferences.width`, `TablePreferences.visibility`, `TablePreferences.sort key/direction`, `TablePreferences.grouping_enabled`).
- [X] T013 Написать тесты ограничений идентификаторов, неэкранированных путей, безопасных аргументов, статусов и optional fields в `tests/controller_integration.rs` по `data-model.md` §1–2,8 и `contracts/git.md` §1.
- [X] T014 Объединить exports доменных типов, repository/operation/errors и preference model в `src/domain/mod.rs`, `src/persistence/mod.rs`, `src/lib.rs`. Убедиться, что модели не зависят от egui.
- [X] T015 [P] Реализовать поиск абсолютного git.exe по сохранённому пути/PATH/стандартным местам, версию/capabilities и валидацию пути без запуска shell в `src/git/executable.rs`. Написать тесты missing/unsupported/выбранного executable в `tests/git_executable.rs` (FR-082, FR-086).
- [X] T016 [P] Реализовать redaction known secrets/credential URLs/разбитых потоковых фрагментов, лимиты 8 MiB global и 1 MiB/operation и truncation в `src/app/output.rs`, `src/git/redaction.rs`. Проверить тестовыми credentials в `tests/output_redaction.rs` до публикации в UI/clipboard (FR-079–080, SC-012).
- [X] T017 [P] Реализовать Windows Job Object для управляемого дерева Git-процесса и ожидания завершения, включая потомков. Изолировать platform API в `src/platform/process.rs`, `src/platform/mod.rs`. Проверить отсутствие окон консоли и корректное завершение в `tests/process_integration.rs`.
- [X] T018 [P] Реализовать platform атомарную замену файла в том же каталоге с backup и проверкой путей и reparse points в `src/platform/files.rs`. Проверить отказ записи, сохранность предыдущего файла и допустимых атрибутов в `tests/atomic_file.rs`.
- [X] T019 Реализовать GitRunner в `src/git/runner.rs`, `src/git/mod.rs`: абсолютный executable, Vec<OsString>, cwd, раздельные stdout/stderr, stdin patch/message, sanitised environment, no pager/machine formats, GIT_OPTIONAL_LOCKS=0 для чтения, no shell, legacy helpers/hooks, redacted Output, cancellation+refresh event. Соблюсти `contracts/git.md` §1,5–6 (FR-079, FR-082–085).
- [ ] T020 Написать и выполнить реальные GitRunner contract tests (binary stdout, rename/path separators, отказ, stdout/stderr без блокировки, отмена, secret URL, сохранение hooks, текущий cwd и ambient Git overrides) в `tests/git_runner.rs` (FR-079–085, SC-010/012). Тестовые expectations из T013 и contract должны быть сформулированы до реализации T019. T020 проверяет их на реальном Git и добавляет найденные регрессии.
- [ ] T021 [P] Реализовать ограниченный pool запросов, bounded channels и отдельную FIFO mutation очередь на `common_git_dir` (с учётом worktrees), приоритет status/diff, cancellation и блокирование конфликтующих операций в `src/app/workers.rs`. Проверить read backpressure и независимые репозитории в `tests/worker_integration.rs` (FR-008, FR-083).
- [X] T022 [P] Реализовать versioned JSON preferences store через directories/serde, async debounce, atomic replace/backup, migration/recovery и независимые defaults в `src/persistence/store.rs`. Покрыть malformed, partial, backup, Unicode, недоступные пути в `tests/persistence_integration.rs` (FR-004, FR-011, FR-061, FR-086).
- [X] T023 [P] Реализовать компактную общую тему, стили таблиц, статусов и служебных строк, измерение DPI, доступные цвета и шрифты в `src/ui/theme.rs`, `src/ui/modules/common.rs` (FR-003, FR-007).
- [ ] T024 Реализовать типизированные Query/Intent/Result/OperationEvent и общий ActionRegistry с ActionDescriptor и validated scope по `contracts/ui.md` §4–5 в `src/app/messages.rs`, `src/app/actions.rs`. Не позволять UI формировать argv, confirmation связывать с immutable target.
- [X] T025 Реализовать RepositoryStore с Arc snapshots, generation/request ID и stale handling, очередью событий и revalidate/repaint при обновлении в `src/app/store.rs`, `src/app/controller.rs`, `src/app/mod.rs` (FR-005–008, FR-083, `data-model.md` §1–2 `RepositorySnapshot.version`, `RepositorySnapshot.refresh_state`).
- [X] T026 Реализовать общий контекст окон/модулей, default DockState Main/Log, native shell и настройку Git executable с файловым диалогом в `src/ui/shell/main.rs`, `src/ui/shell/mod.rs`, `src/ui/docking.rs`, `src/ui/modules/mod.rs`, `src/ui/toolbar.rs`. Один контроллер и отдельные контексты окна, пустые placeholders заменяются реальными модулями по историям (FR-001–005, FR-007–008, FR-045).
- [X] T027 Проверить foundation через `tests/controller_integration.rs`, `tests/persistence_integration.rs`, `tests/git_runner.rs` и минимальный native запуск `src/main.rs`. Проверить невозможность применения запоздалого события к другому репозиторию и доступность UI при missing Git.

**Checkpoint**: Тесты запуска Git без shell, stale событий, serial mutation, redaction и persistence проходят. Пробный Main получает типизированное событие из worker.

---

## Phase 3: User Story 1 — Открыть репозиторий и увидеть его состояние (Priority: P1) 🎯 MVP

**Goal** — Открытие, clone/init, выбор и сохранение репозиториев. Актуальные RnB, Files и Journal.

**Independent Test** — На двух временных репозиториях открыть и переключить контекст, перезапустить, раскрыть ветки/теги/stash, проверить внешнее изменение и Clone/Init по Quickstart §2–3.

### Tests

- [X] T028 [P] [US1] Задать fixture тесты репозиториев, пустого HEAD, detached, rename, утерянного пути, multiple remotes/refs и status porcelain v2 в `tests/git_integration.rs` по `contracts/git.md` §2. Проверить expected failures до реализации (FR-009–018).
- [X] T029 [P] [US1] Задать controller/UI acceptance тесты двух репозиториев, обновления и восстановления последнего активного repo в `tests/repository_controller.rs` по `contracts/ui.md` §1–3 (FR-005–006, FR-011–013, FR-017).

### Implementation

- [X] T030 [P] [US1] Определить FileEntry, FileIdentity, FileRowId, FileView, FileCatalog и вычисление двух осей StageState в `src/domain/files.rs` по `data-model.md` §3 (`FileEntry.repo_id`, `FileEntry.path`, `FileEntry.previous_path`, `FileEntry.status_index`, `FileEntry.status_worktree`, `FileEntry.conflict_stages`, `FileEntry.rename_kind`, `FileEntry.modes`, `FileEntry.object_ids`, `FileEntry.size`, `FileEntry.changed_at`, `FileEntry.lfs_status`, `FileEntry.tracked`, `FileIdentity.repo_id`, `FileIdentity.path`, `FileIdentity.context`, `FileRowId.FileIdentity`, `FileRowId.group`, `FileView.source_version`, `FileView.context`, `FileView.query`, `FileView.grouping_enabled`, `FileView.sort`, `FileView.preferences`, `FileView.selected_rows`, `FileCatalog.repo_id`, `FileCatalog.paths_snapshot_version`, `FileCatalog.tracked/untracked paths`, `FileCatalog.canonical total of unique paths`).
- [X] T031 [P] [US1] Определить CommitRecord, HistoryQuery и HistoryBatch по `data-model.md` §5 (`CommitRecord.oid`, `CommitRecord.parents`, `CommitRecord.author_name`, `CommitRecord.author_email`, `CommitRecord.author_timestamp`, `CommitRecord.committer_timestamp`, `CommitRecord.subject`, `CommitRecord.body`, `CommitRecord.refs`, `HistoryQuery.repo_id`, `HistoryQuery.selected_ref_oids`, `HistoryQuery.file_path`, `HistoryQuery.request_id`, `HistoryQuery.limit`, `HistoryBatch.query_id`, `HistoryBatch.order`, `HistoryBatch.commits`, `HistoryBatch.terminal flag`, `HistoryBatch.source_generation`) в `src/domain/history.rs`.
- [X] T032 [US1] Реализовать проверку каталога и discovery (root/git-dir/common-dir/bare), canonical repository identity, add/open/remove list без удаления файлов, duplicate detection в `src/git/repository.rs` и `src/app/repositories.rs` (FR-009–011, FR-086).
- [X] T033 [US1] Реализовать NUL-safe parser status --porcelain=v2 с header и record 1/2/u/? и обоими путями rename. Прочитать HEAD/refs/upstream/remotes/stash через форматы Git в `src/git/parsers.rs`, `src/git/repository.rs`. Собрать атомарный RepositorySnapshot с состоянием unreadable/unborn/detached (FR-007, FR-012–013, FR-015, FR-018).
- [X] T034 [US1] Реализовать ls-files -z каталог уникальных путей и lazy metadata включая deleted/untracked. Вычислить скрытые чистые файлы без обхода диска при каждом кадре в `src/git/repository.rs`, `src/app/file_catalog.rs` (FR-018–019).
- [X] T035 [P] [US1] Реализовать базовый bounded git log query по HEAD с explicit format, empty HEAD и первой страницей для Journal в `src/git/history.rs`. Принять общие history types, добавить тесты в `tests/journal_integration.rs` (FR-035, FR-044).
- [X] T036 [P] [US1] Реализовать notify watcher для активных worktree и Git metadata directories, rewatch, debounce 200–350 ms, fallback refresh on focus/manual в `src/platform/watcher.rs` и тесты в `tests/watcher_integration.rs` (FR-017).
- [X] T037 [US1] Интегрировать Discover/RefreshSnapshot, FileCatalog и initial Journal query в `src/app/controller.rs`, `src/app/store.rs`, `src/app/repositories.rs`: отменять старые запросы при смене repo, восстановить выбор и scroll только при совпадающем ID, refresh after external update и persisted active repo (FR-005–006, FR-011, FR-013, FR-017).
- [X] T038 [US1] Реализовать Init/Clone с явным source/target/initial branch, проверкой входных данных и добавлением repo после подтверждённого успеха в `src/git/operations.rs`, `src/ui/shell/repository_dialogs.rs`, `src/app/actions.rs` (FR-010, FR-054). Локальный Clone доступен в MVP, HTTPS/SSH полировка входит в US3.
- [X] T039 [P] [US1] Реализовать RnB tree с активным repo, раскрытием Local/remote/Tags/Stash и highlight текущей ветки, Add/Remove/Open/Refresh/Clone/Init в `src/ui/modules/rnb.rs` (FR-009–013, FR-015).
- [X] T040 [P] [US1] Реализовать начальную виртуализированную таблицу changed files, Name/Stage/Relative Directory/Index State/Working Tree State и hidden count, empty/error/loading в `src/ui/modules/files.rs` (FR-018–019, FR-023). Полная интерактивная фильтрация и split — US2.
- [X] T041 [P] [US1] Реализовать Journal с последними коммитами, hash, author, date, subject, progress и empty state в `src/ui/modules/journal.rs` (FR-035, FR-044). Открытие Log добавляется в US4.
- [X] T042 [US1] Подключить RnB, Files, Journal к Main, общий selection context, Open/Clone/Init, refresh, доступный стандартный toolbar и служебные строки, обновление ошибок в `src/ui/shell/main.rs`, `src/ui/modules/mod.rs`, `src/ui/toolbar.rs`, `src/ui/modules/output.rs` (FR-001–003, FR-005–008, FR-045, FR-085–086). Сразу показать базовый поток реальных команд и итог операции из T016/T019, чтобы MVP был прозрачным (FR-079). US8 расширяет представление.
- [X] T043 [US1] Запустить тесты `tests/git_integration.rs`, `tests/repository_controller.rs`, `tests/journal_integration.rs`, `tests/watcher_integration.rs` и выполнить Quickstart §2–3 на двух репозиториях. Замер ready status SC-002 в `benches/scenarios.rs` и проверить доступность MVP. Проверить отсутствие ложного stale отражения и сохранение selection при внешнем refresh.

**Checkpoint**: На двух временных репозиториях открыть и переключить контекст, перезапустить, раскрыть ветки/теги/stash, проверить внешнее изменение и Clone/Init по Quickstart §2–3.

---

## Phase 4: User Story 2 — Найти, проверить и подготовить файлы (Priority: P1)

**Goal** — Полноценная Files, рабочий diff, file/hunk staging, unstage и discard с корректным индексом.

**Independent Test** — Fixture с clean, renamed, binary, deleted, untracked и partial staged. Поиск/разделение, изменение только заданного фрагмента и отказ на stale diff, сверка Git состояния.

### Tests

- [ ] T044 [P] [US2] Задать реальные Git fixture assertions для Stage/Unstage/Discard file и hunk, включая unborn, partial, new/deleted, binary, rename, EOL, stale snapshot и внешние изменения в `tests/mutation_integration.rs` по `contracts/git.md` §3–4 (FR-027–034, FR-048–050, SC-006).
- [ ] T045 [P] [US2] Задать тесты UI model поиска, unique hidden count, grouping, сортировки/selection, сохранения колонок и historical mutation disabled в `tests/files_controller.rs` (FR-018–026, SC-003/004).

### Implementation

- [ ] T046 [US2] Определить `DiffKey`, `DiffDocument`, `Hunk`, `PatchIntent` и token в `src/domain/diff.rs` по `data-model.md` §4 (`DiffKey.repo_id`, `DiffKey.path`, `DiffKey.old_path`, `DiffKey.comparison`, `DiffKey.source_revision`, `DiffKey.content_token`, `DiffDocument.key`, `DiffDocument.metadata`, `DiffDocument.binary/large/unsupported reason`, `DiffDocument.hunks`, `DiffDocument.line_alignment`, `DiffDocument.size`, `DiffDocument.completeness`, `Hunk.HunkId`, `Hunk.old/new ranges`, `Hunk.old/new text bytes`, `Hunk.context lines`, `Hunk.patch offset`, `Hunk.display lines`, `PatchIntent.repo_id`, `PatchIntent.diff_key`, `PatchIntent.hunk_id(s)`, `PatchIntent.action`, `PatchIntent.preview`, `PatchIntent.confirmation`, `PatchIntent.request_id`).
- [x] T047 [P] [US2] Реализовать in-memory substring search без учёта регистра, счётчик уникальных скрытых путей, Combined/Staged/Unstaged/Clean группировку и сортировку в `src/app/files_view.rs`. Использовать поколения запроса и видимые строки (FR-019–021, FR-026).
- [ ] T048 [P] [US2] Реализовать lazy metadata в `src/git/file_metadata.rs`: Name/Stage/relative directory/extension/index/LFS/last changed/relative path/renamed path/size/working tree state. Check-attr -z и отсутствие данных явно, без LFS transfer (FR-022–023, FR-025–026).
- [ ] T049 [P] [US2] Реализовать рабочий/staged diff read через git diff с no-ext-diff/no-textconv, untracked no-index, raw bytes отдельно от display, file headers, hunk ranges, alignment, binary/large reasons и bounded cache в `src/git/diff.rs`, `src/git/diff_parser.rs` (FR-027–030, FR-033).
- [x] T050 [P] [US2] Реализовать Stage/Unstage/Discard отдельных и нескольких путей в `src/git/file_operations.rs`: включить удаления, unborn rm --cached, restore worktree из индекса, отдельные подтверждённые режимы удаления untracked и staged/full discard, проверка target scope (FR-048–050).
- [x] T051 [US2] Реализовать безопасный Hunk apply protocol с content token и проверкой свежего index/head/worktree, --check, apply cached/reverse или worktree reverse, patch stdin, сохранением контекста, отдельными unsupported случаями и reread в `src/git/patch.rs` (FR-031–032, SC-006).
- [x] T052 [US2] Интегрировать Diff/Stage/Unstage/Discard, selected axis, stale selection, confirmation, refresh и mutation serialization в `src/app/controller.rs`, `src/app/actions.rs`, `src/app/diff_state.rs` (FR-024, FR-027–032, FR-048–050).
- [ ] T053 [P] [US2] Расширить Files до ввода фильтра, hidden count, toggle split, нейтральной секции чистых, multiselect, контекстного меню, настройки/сортировки всех 11 колонок и независимых table prefs в `src/ui/modules/files.rs` (FR-018–026).
- [ ] T054 [P] [US2] Реализовать Changes с unified и side-by-side, synchronized scroll, line numbers, additions/deletions, navigation, file/versions header, tooltips и hunk buttons, binary/unsupported fallback в `src/ui/modules/changes.rs` (FR-027–034).
- [x] T055 [US2] Подключить action buttons Stage/Unstage/Discard, диалог выбора при пустом выделении и preview подтверждения с immutable scope в `src/ui/toolbar.rs`, `src/ui/shell/action_dialogs.rs` (FR-045, FR-048–050). Сохранить отдельные операции Stage/Unstage/Discard доступными только для соответствующей оси. Исторический контекст read-only.
- [ ] T056 [US2] Выполнить `tests/mutation_integration.rs`, `tests/files_controller.rs` и Quickstart §3. Измерить search, selection и 100 KiB diff в `benches/scenarios.rs`, подтвердить сохранность untouched worktree/index (SC-003/004/006).

**Checkpoint**: Fixture с clean, renamed, binary, deleted, untracked и partial staged. Поиск/разделение, изменение только заданного фрагмента и отказ на stale diff, сверка Git состояния.

---

## Phase 5: User Story 3 — Создать коммит и синхронизироваться (Priority: P1)

**Goal** — Коммит из индекса, черновики, Fetch/Fetch All/Pull/Push и безопасная аутентификация.

**Independent Test** — Два клона и bare remote: Commit только staged, Fetch без изменения HEAD/worktree, Pull/Push, Commit & Push при успехе и отклонении, ошибки credentials.

### Tests

- [ ] T057 [P] [US3] Задать fixture проверки commit validation, hook отказа, частичного состояния, commit draft и Commit & Push с неуспешной отправкой в `tests/commit_integration.rs` (FR-058–062, SC-006/010).
- [ ] T058 [P] [US3] Задать локальные bare remote tests Fetch, Fetch All, Pull merge/rebase, Push/upstream, remote rejection, offline и credential helper в `tests/remote_integration.rs` по `contracts/git.md` §3,5 (FR-051–054, FR-062, FR-081–082, SC-010–012).

### Implementation

- [ ] T059 [P] [US3] Реализовать CommitRunner с preflight staged count/status/message/author и action scope, stdin commit --file=-, подтверждение успеха exit+HEAD, обработку hook ошибок и explicit selection staging при отсутствии индекса в `src/git/commit.rs` (FR-058–060).
- [x] T060 [P] [US3] Реализовать защищённый локальный askpass channel, nonce/challenge, cancellation и per-operation isolation в `src/platform/credentials.rs`. Тестировать transport и отсутствие secrets через `tests/credential_ipc.rs` (FR-081, SC-012).
- [x] T061 [US3] Реализовать режим askpass helper в `src/main.rs`, `src/app/credentials.rs`, интеграцию GitRunner с Git Credential Manager/SSH/askpass, GIT_TERMINAL_PROMPT=0, без раскрытия secrets. Сохранить существующие helpers и SSH config в `src/git/runner.rs` (FR-081–082, SC-012).
- [x] T062 [US3] Реализовать сеть в `src/git/remote.rs`: Fetch выбранного remote, Fetch All с результатом каждого, Pull с выбранным merge/rebase и явным upstream, Push explicit refspec/set upstream/no force, сохранение частичных результатов и refresh (FR-051–053).
- [x] T063 [US3] Реализовать CommitDraft per repository, асинхронное сохранение/восстановление и очистку только после успешного commit в `src/app/commit_drafts.rs`, `src/persistence/store.rs` по `data-model.md` §6 `CommitDraft.repository_id`, `CommitDraft.message`, `CommitDraft.modified_at` (FR-061).
- [x] T064 [US3] Реализовать составное действие CommitAndPush и stage_results, retry Push без нового commit. Связать credentials, remote и commit с неизменяемым scope в `src/app/controller.rs`, `src/app/actions.rs`, `src/app/commit_flow.rs` (FR-058–062, FR-083, FR-085).
- [ ] T065 [P] [US3] Реализовать модуль Commit с multiline draft, staged count, Commit/Commit & Push, validation и выбором Stage при пустом индексе в `src/ui/modules/commit.rs` (FR-058–062).
- [x] T066 [P] [US3] Реализовать Pull split-button с Fetch/Fetch All, remote/upstream selection, Merge/Rebase предпочтения и явную отправку в `src/ui/toolbar.rs`, `src/ui/shell/remote_dialogs.rs` (FR-045, FR-051–053). Подключить сетевой Clone из US1 к общей auth orchestration и обработке ошибок назначения.
- [x] T067 [P] [US3] Реализовать credential dialog/cancel и управление интерактивной ошибкой в `src/ui/shell/credential_dialog.rs` по `contracts/ui.md` §5 (FR-081).
- [ ] T068 [US3] Провести `tests/commit_integration.rs`, `tests/remote_integration.rs`, `tests/credential_ipc.rs` и Quickstart §3/6, проверить Commit & Push partial result и отсутствие секретов в Output/clipboard (SC-006/010–012).

**Checkpoint**: Два клона и bare remote: Commit только staged, Fetch без изменения HEAD/worktree, Pull/Push, Commit & Push при успехе и отклонении, ошибки credentials.

---

## Phase 6: User Story 4 — Работать с историей и ветками (Priority: P1)

**Goal** — Отдельный Log с графом, связанными модулями, изучением истории и операциями веток/тегов.

**Independent Test** — На репозитории с merge, divergent refs, тегом и root commit открыть Log из Journal, проверить родителей/файлы/дифф, фильтр веток, detached и CRUD refs по Quickstart §4.

### Tests

- [ ] T069 [P] [US4] Задать real-repo tests для streaming log, merge parents, rename/file history, root tree, выбранной области и исторических файлов в `tests/history_integration.rs` (FR-025, FR-034–044, SC-005).
- [ ] T070 [P] [US4] Задать tests для create/switch/delete branch и tag, tracking, clean/dirty, detached, текущей ветки, remote deletion confirmation в `tests/ref_operations.rs` (FR-014–016).
- [ ] T071 [P] [US4] Задать topology fixtures со split/merge, shared parents, cross-page lanes, dedup и фильтрами в `tests/graph_layout.rs`. Проверить фактические parent edges и generation cancellation (FR-039–044).

### Implementation

- [ ] T072 [US4] Определить HistoricalFile, ReverseEdges, GraphState, LaneRow по `data-model.md` §3,5 (`HistoricalFile.commit_oid`, `HistoricalFile.parent_oid`, `HistoricalFile.current_path`, `HistoricalFile.old_path`, `HistoricalFile.status`, `HistoricalFile.object_ids/modes`, `ReverseEdges.parent_oid`, `ReverseEdges.child_oid`, `GraphState.selected_refs`, `GraphState.pinned_head`, `GraphState.selected_commit`, `GraphState.selected_parent`, `GraphState.visible_range`, `GraphState.lanes`, `GraphState.continuation markers`, `GraphState.loaded_count`, `GraphState.completeness`, `LaneRow.oid`, `LaneRow.lane`, `LaneRow.edges`, `LaneRow.ref labels`) в `src/domain/history.rs`, `src/domain/files.rs`.
- [ ] T073 [US4] Расширить `src/git/history.rs` bounded streaming log --topo-order с resolved OID roots, запросом и отменой по generation, first batch ≥100, последующие страницы и file history, commit details. Хранить bounded cache и обновлять known children (FR-035, FR-037, FR-039–044).
- [ ] T074 [P] [US4] Реализовать исторический каталог через ls-tree и diff --name-status с root diff-tree, lazy metadata, parent selection и поиск по снимку в `src/git/historical_files.rs` (FR-025–026, FR-038).
- [x] T075 [P] [US4] Реализовать lane builder с сохранением активных линий между страницами, истинными parent links, дедупликацией OID и continued edges в `src/history_graph/mod.rs`, `src/history_graph/lanes.rs` без egui (FR-039–044).
- [x] T076 [P] [US4] Реализовать безопасные create/checkout/delete branch, tracking branch, create/delete tag, checkout tag detached и подтверждённые remote branch/tag delete в `src/git/ref_operations.rs`. Проверка ref name/target/current branch/remote separation и обновление refs (FR-014–016).
- [x] T077 [US4] Реализовать исторический diff с parent OID (включая root empty tree и rename paths), immutable cache и отключёнными mutation intents в `src/git/diff.rs`, `src/app/diff_state.rs` (FR-025, FR-034, FR-038).
- [ ] T078 [US4] Реализовать LogSelection и graph query state, закреплённый HEAD, branch toggles, parent selection, click navigation, stale generation, shared history/Files/Changes projection в `src/app/history_state.rs`, `src/app/controller.rs` по `contracts/ui.md` §3 (FR-005–006, FR-036–044).
- [ ] T079 [P] [US4] Реализовать Graph: ветки слева, визуальные lanes справа, виртуальные строки, commit labels, активный HEAD, selection, filters и progress/incomplete indicators в `src/ui/modules/graph.rs` (FR-039–044).
- [ ] T080 [P] [US4] Реализовать Commit Info с полным hash, copy, автором/датой, сообщением, parent/known-child navigation, выбором parent и completeness в `src/ui/modules/commit_info.rs` (FR-037–038).
- [x] T081 [P] [US4] Реализовать context history actions и branch/tag dialogs с preview, target/remote distinction, checkout detached reminder, tracking branch в `src/ui/shell/ref_dialogs.rs`, `src/ui/modules/rnb.rs` (FR-014–016, FR-043).
- [x] T082 [US4] Интегрировать native Log viewport с independent repo/window context и default Graph/Commit Info/Files/Changes, повторное открытие, Journal double-click, file history, historical column defaults и read-only Changes в `src/ui/shell/log.rs`, `src/ui/shell/mod.rs`, `src/ui/modules/journal.rs`, `src/ui/modules/files.rs`, `src/ui/modules/changes.rs`, `src/ui/docking.rs` (FR-001–006, FR-024–026, FR-034–044).
- [ ] T083 [US4] Подключить branch/tag operations в action registry, тулбар, RnB и output, после mutation обновлять refs, snapshot и graph query в `src/app/actions.rs`, `src/app/controller.rs`, `src/ui/toolbar.rs` (FR-014–016, FR-047).
- [ ] T084 [US4] Выполнить `tests/history_integration.rs`, `tests/ref_operations.rs`, `tests/graph_layout.rs`, Quickstart §4 и измерение first-page ≥100/≤2 s в `benches/scenarios.rs` (SC-005/006).

**Checkpoint**: На репозитории с merge, divergent refs, тегом и root commit открыть Log из Journal, проверить родителей/файлы/дифф, фильтр веток, detached и CRUD refs по Quickstart §4.

---

## Phase 7: User Story 5 — Сохранить изменения и выполнять расширенные Git-операции (Priority: P1)

**Goal** — Stash, Merge/Rebase/Cherry-Pick/Revert/Reset, незавершённые состояния и безопасное продолжение/отмена.

**Independent Test** — На отдельных fixtures сравнить refs, индекс и рабочее дерево для stash и всех расширенных команд, в том числе конфликт/restart и отмену. Разрешение текста появляется в US6.

### Tests

- [ ] T085 [P] [US5] Задать tests Save/Apply/Drop Stash с untracked, существующим stash, изменением его позиции и конфликтным apply в `tests/stash_integration.rs` (FR-055–057, SC-006).
- [ ] T086 [P] [US5] Задать real repo tests для Merge, ff-only, Rebase, Cherry-Pick с mainline/order, Revert, Soft/Mixed/Hard Reset, отказа dirty/index lock/hook, операции в progress после reopen и Continue/Skip/Abort в `tests/advanced_operations.rs` (FR-063–070, SC-006/010).

### Implementation

- [ ] T087 [P] [US5] Реализовать stash list consistency, содержимое, Save Stash message/untracked, Apply с selector re-resolve/OID и Drop с confirmation в `src/git/stash.rs`. Гарантировать сохранение записи при apply (FR-055–057, `data-model.md` §2 `StashEntry.ref selector`, `StashEntry.object_id`).
- [x] T088 [P] [US5] Реализовать Merge и Rebase с target resolution, FF only/standard, подтверждённым направлением и защитой rewritten history в `src/git/merge_rebase.rs` (FR-063–064).
- [x] T089 [P] [US5] Реализовать ordered Cherry-Pick, mainline selection для merge, Revert и partial stage results, Soft/Mixed/Hard Reset с target/head/index/worktree preconditions в `src/git/commit_operations.rs` (FR-065–067).
- [ ] T090 [US5] Реализовать detection незавершённых операций из rev-parse --git-path + index conflict, rebase/sequencer metadata, capabilities Continue/Skip/Abort, штатные --continue/--abort и управляемый редактор сообщения в `src/git/operation_state.rs`, `src/git/operations.rs`. Проверять `data-model.md` §2 `RepositorySnapshot.active_operation`, `ActiveOperation.continuation/skip/abort capabilities` (FR-069–070, FR-078).
- [ ] T091 [US5] Интегрировать state detection при открытии/refresh и после завершения mutation, distinguish Failed/Conflicted/Cancelled, обновить immutable action targets, confirmations и recovery/retry в `src/git/repository.rs`, `src/app/actions.rs`, `src/app/controller.rs` (FR-007, FR-068–070, FR-085).
- [ ] T092 [P] [US5] Реализовать Save/Apply/Drop Stash диалоги, выбор сообщения и untracked, список stash и отображение содержимого в `src/ui/shell/stash_dialogs.rs`, `src/ui/modules/rnb.rs` (FR-055–057).
- [x] T093 [P] [US5] Реализовать диалоги Merge/Rebase/Cherry-Pick/Revert/Reset с выбором target, modes, mainline, явно описанным эффектом и подтверждениями в `src/ui/shell/advanced_dialogs.rs` (FR-063–068).
- [ ] T094 [US5] Интегрировать расширенные действия в registry, RnB/Graph контекстные меню, Toolbar, banner in-progress, продолжение/отмену/пропуск и error reasons в `src/ui/modules/rnb.rs`, `src/ui/modules/graph.rs`, `src/ui/shell/main.rs`, `src/ui/toolbar.rs` (FR-047, FR-068–070). Связать конфликтный статус stash apply с доступом к Resolve после US6.
- [ ] T095 [US5] Выполнить `tests/stash_integration.rs`, `tests/advanced_operations.rs` и Quickstart §5 для stash, reset, advanced commands, restart/recovery. Подтвердить refs/index/worktree во всех режимах (SC-006/010).

**Checkpoint**: На отдельных fixtures сравнить refs, индекс и рабочее дерево для stash и всех расширенных команд, в том числе конфликт/restart и отмену. Разрешение текста появляется в US6.

---

## Phase 8: User Story 6 — Разрешить конфликт (Priority: P1)

**Goal** — Отдельное трёхпанельное окно Ours / Result / Theirs, взаимодействие с Git-стадиями, ручное/гранулярное решение, Save и Mark Resolved.

**Independent Test** — Текстовые, бинарные и modify/delete конфликты нескольких файлов. Выбрать фрагменты, вручную редактировать, сохранить, отдельно stage, продолжить или отменить, проверить внешний stale/restart.

### Tests

- [ ] T096 [P] [US6] Задать real repo conflict fixtures merge/rebase/cherry-pick/revert и stash, text/add-add/modify-delete/rename/binary, missing stages, multi-file, save vs mark, stale and abort в `tests/conflict_integration.rs` по `contracts/git.md` §5 (FR-071–078, SC-007).
- [ ] T097 [P] [US6] Задать editor state tests take-fragment, manual/undo/redo, marker check, close Save/Discard/Cancel, external changes, failed writes и сохранение черновика в `tests/conflict_editor_state.rs` по `contracts/ui.md` §1,3 (FR-072–077).

### Implementation

- [ ] T098 [US6] Определить `ConflictSession`, `ConflictSource`, `ConflictBlock`, state transitions Loaded/Edited/Saving/Saved/MarkingResolved/Resolved/Error в `src/domain/conflict.rs` по `data-model.md` §7 (`ConflictSession.repo_id`, `ConflictSession.session_id`, `ConflictSession.operation_kind`, `ConflictSession.paths`, `ConflictSession.current_path`, `ConflictSession.snapshot_version`, `ConflictSession.index_stages`, `ConflictSession.source_version`, `ConflictSession.result_draft`, `ConflictSession.dirty`, `ConflictSession.save_state`, `ConflictSource.Blob`, `ConflictSource.oid`, `ConflictSource.mode`, `ConflictSource.bytes`, `ConflictSource.label`, `ConflictBlock.id`, `ConflictBlock.range in each input/result`, `ConflictBlock.disposition`, `ConflictBlock.marker/context fingerprints`).
- [ ] T099 [P] [US6] Реализовать загрузку стадий ls-files -u -z и blob по OID, labels Ours/Theirs согласно реальному Git/rebase context, отсутствующие stages, список conflicting paths, binary/large handling в `src/git/conflict.rs` (FR-071–073, FR-076).
- [ ] T100 [P] [US6] Реализовать сопоставление Result conflict markers с blocks, fragment selection и undo/redo/manual edits, remaining count и version fingerprints в `src/app/conflict_document.rs` (FR-073–074).
- [x] T101 [US6] Реализовать Save через атомарную замену в том же каталоге, verify stages/worktree source version, safe path, missing/binary/deletion option и reread. Отдельно Mark Resolved через Git add/rm со сверкой unmerged, блокировать неуспешный Save и предупреждать о remaining markers в `src/git/conflict.rs` (FR-074–077).
- [ ] T102 [US6] Реализовать ConflictSession controller с transitions, stale detection, запретом подмены несохранённого Result, refresh selected repo, mark resolved/continue/skip/abort по capabilities и подтверждению в `src/app/conflict_state.rs`, `src/app/controller.rs`, `src/app/actions.rs` (FR-071, FR-074–078).
- [ ] T103 [US6] Реализовать трёхпанельный editor с read-only Ours/Theirs, multiline Result, синхронной прокруткой, labels, block navigation, Take Ours/Theirs, whole-side/intentional deletion, save status и ограничением больших файлов, с поддержкой clipboard/IME, в `src/ui/conflict_editor.rs` (FR-072–077).
- [ ] T104 [US6] Создать native Conflict Resolution viewport с file list/next-prev, close/multi-file dirty prompt, Save/Mark Resolved и Continue/Abort, интегрировать Resolve из Files и banner в Main в `src/ui/shell/conflict.rs`, `src/ui/shell/mod.rs`, `src/ui/modules/files.rs`, `src/ui/shell/main.rs` (FR-001, FR-071–078).
- [ ] T105 [US6] Провести `tests/conflict_integration.rs`, `tests/conflict_editor_state.rs`, Quickstart §5. Сравнить bytes/stages/status после Save/Mark/Continue/Abort и убедиться в сохранности черновика при ошибке (SC-007/010).

**Checkpoint**: Текстовые, бинарные и modify/delete конфликты нескольких файлов. Выбрать фрагменты, вручную редактировать, сохранить, отдельно stage, продолжить или отменить, проверить внешний stale/restart.

---

## Phase 9: User Story 7 — Настроить рабочее пространство (Priority: P2)

**Goal** — Полное редактирование layouts, колонок, кнопок/разделителей и независимое восстановление Main/Log.

**Independent Test** — Настроить Main/Log и toolbar, проверить hide/show/move/resize и независимый reset, 20 перезапусков с сохранением каждой настройки.

### Tests

- [ ] T106 [P] [US7] Задать layout persistence и action catalog tests с corrupted schema, duplicate columns, invalid ratios, absent monitor, unknown module/action, независимым Main/Log reset в `tests/layout_integration.rs` (FR-002–004, FR-022–023, FR-046–047, FR-086, SC-008).
- [ ] T107 [P] [US7] Задать UI controller tests drag/move/resize/hide/show modules, add/remove/reorder buttons/separators, Save/Cancel/Reset и applicability зависит от контекста в `tests/customization_controller.rs` (FR-003–008, FR-045–047).

### Implementation

- [ ] T108 [US7] Реализовать persistent docking schema mapping со стабильными ModuleId, split/tab/ratio validation, missing display geometry fallback, независимыми MainLayout/LogLayout и defaults в `src/persistence/layout.rs`, `src/ui/docking.rs` по `data-model.md` §6 `PreferencesDocument.MainLayout`, `PreferencesDocument.LogLayout`, `PreferencesDocument.window_geometry` (FR-002–004, FR-086).
- [x] T109 [P] [US7] Реализовать управление видимостью, перенос, resize модулей и независимый Reset Layout для каждого окна, меню добавления Graph/Commit Info и прочих модулей, safe dirty states в `src/ui/shell/layout_menu.rs` (FR-003–004).
- [ ] T110 [P] [US7] Реализовать полный ActionDescriptor catalog FR-047 (стандартный набор, Fetch/All, Clone/Init/Open, Refresh/Log, branch/tag, Merge/Rebase/Cherry-Pick/Revert/Reset, Continue/Abort), scope/availability reason, единая registry dispatch в `src/app/action_catalog.rs` (FR-045–047).
- [x] T111 [US7] Реализовать ToolbarLayout editor add/remove/reorder button/separator, Save/Cancel/Reset и durable ActionId/SeparatorId, invalidate unavailable/unknown actions, оригинальный порядок по FR-045 в `src/ui/toolbar_editor.rs`, `src/ui/toolbar.rs`, `src/persistence/model.rs` по `data-model.md` §6 `PreferencesDocument.toolbar_layout` (FR-045–047).
- [ ] T112 [US7] Интегрировать сохранение независимых column visibility/order/width/sort/grouping между Main/Log и context, theme light/dark, geometry и layout changes, восстановление fallback и ошибку записи в `src/persistence/store.rs`, `src/app/controller.rs`, `src/ui/modules/files.rs`, `src/ui/shell/main.rs`, `src/ui/shell/log.rs` (FR-003–004, FR-022–023, FR-026, FR-086).
- [ ] T113 [US7] Пройти `tests/layout_integration.rs`, `tests/customization_controller.rs`, `tests/persistence_integration.rs` и Quickstart §6, 20 циклов проверить SC-008 и исходное расположение/набор модулей из FR-002.

**Checkpoint**: Настроить Main/Log и toolbar, проверить hide/show/move/resize и независимый reset, 20 перезапусков с сохранением каждой настройки.

---

## Phase 10: User Story 8 — Диагностировать команды и ошибки (Priority: P2)

**Goal** — Полноценный Output с реальными командами и результатами, восстановление после ошибок, отзывчивая операция и диагностика.

**Independent Test** — Выполнить успешную локальную и отклонённую/долгую сетевую команды, проверить redacted журнал/copy, актуальное состояние, retry/refresh и действие в другом окне.

### Tests

- [ ] T114 [P] [US8] Задать Output contract tests по `contracts/ui.md` §2,5 и `contracts/git.md` §1,5–6: live output, code, repo scope, partial results, truncation/copy/clear, error and retry в `tests/output_controller.rs` (FR-079–085, SC-010/012).
- [ ] T115 [P] [US8] Задать test задержки реального контролируемого процесса на 30 s, независимых permitted actions, cancellation/resnapshot и nonconflicting repo в `tests/responsiveness_integration.rs` (FR-008, FR-082–083, SC-011).

### Implementation

- [ ] T116 [US8] Расширить safe Output aggregation в `src/app/output.rs`, `src/app/controller.rs`: timestamps, args/cwd/repo, streams, exit code, partial stage status, cancellation, truncation, immutable operation IDs, selected repository filtering и bounded transport. Очистка затрагивает лишь отображение (FR-079–080, FR-083–085).
- [ ] T117 [US8] Реализовать виртуализированный Output модуль в `src/ui/modules/output.rs` с состояниями running/completed/failed/conflicted/cancelled, безопасным копированием, clear, фильтром контекста, диагностическим действием и переходом к ошибке (FR-079–080, FR-085). Расширить базовое представление из T042 и сохранить ранее доступные операции.
- [ ] T118 [US8] Реализовать централизованное UI представление classified errors, actionable Refresh/Retry/Choose target/Resolve/View Output, warning при failed prefs, disabled reasons и non-blocking progress/cancel в `src/ui/shell/operation_feedback.rs`, `src/ui/shell/main.rs`, `src/ui/shell/log.rs`, `src/app/actions.rs` (FR-007–008, FR-082–086).
- [x] T119 [US8] Подключить Output полноценного Main и опционального Log через общий ModuleView в `src/ui/modules/mod.rs`, `src/ui/docking.rs`, validate selected repo scoping (FR-003, FR-005, FR-079–080).
- [ ] T120 [US8] Выполнить `tests/output_controller.rs`, `tests/output_redaction.rs`, `tests/responsiveness_integration.rs` и Quickstart §6, измерить 100 взаимодействий при delayed operation, проверить ошибки/секреты и retry без повторного commit (SC-010–012).

**Checkpoint**: Выполнить успешную локальную и отклонённую/долгую сетевую команды, проверить redacted журнал/copy, актуальное состояние, retry/refresh и действие в другом окне.

---

## Phase 11: Polish & Cross-Cutting Concerns

**Goal** — Выполнить полную регрессию, проверить измеримые критерии и подготовить portable Windows release.

**Independent Test** — Все функциональные истории и SC-001–012 подтверждены или измеренные отклонения рассмотрены перед релизом. Компактный ZIP запускается на чистом профиле с внешним Git.

- [x] T121 [P] Создать воспроизводимый benchmark fixture (20k tracked, 200 changed, 50 branches, 50k commits) с фиксированными seed и manifest, быстрым Git fast-import в `tests/fixtures/performance.rs`. Данные генерируются во временном каталоге по Quickstart §7.
- [ ] T122 [P] Расширить регрессионную матрицу edge cases и baseline/reference Git comparison в `tests/git_integration.rs`, `tests/mutation_integration.rs`, `tests/conflict_integration.rs`: Unicode/space/literal special paths, empty repo, detached, linked worktree, multiple remotes, external race, rename/deletion, binary, no upstream, denied hooks, stash selector change (FR-009–086, SC-006/007/010).
- [ ] T123 Реализовать и запустить release-mode performance harness с instrumentation UI/queries/child-process memory, 20/100 повторностей и p95 в `benches/scenarios.rs`. Замерить cold launch, idle memory, status, search, selection, diff, first graph page и network delay по SC-001–005/011.
- [ ] T124 Профилировать подтверждённые bottlenecks и оптимизировать в `src/app/workers.rs`, `src/git/history.rs`, `src/git/diff.rs`, `src/ui/modules/files.rs`, `src/ui/modules/graph.rs`, `src/ui/modules/changes.rs` только по результатам замеров: bounded history/diff/Output budgets, virtualization, event-driven repaint, Git batching. Повторить SC-001–005/011. Если проблема в immutable reads после оптимизации CLI, решение о gix оформить отдельно с parity tests.
- [ ] T125 Выполнить security/correctness regression `tests/git_runner.rs`, `tests/credential_ipc.rs`, `tests/output_redaction.rs`, `tests/advanced_operations.rs`, `tests/remote_integration.rs`: no shell, no secrets, exact scope, no unintended mutations, recovery, aliases/ambient config и Git locks (SC-006/010/012).
- [ ] T126 Провести native UI matrix на Windows 10/11, 100/125/150/200% DPI, клавиатура, IME/Unicode, clipboard, RDP, multi-monitor и отдельные native окна, error/missing Git, offline и независимые layouts по `specs/001-git-desktop-client/quickstart.md`. Исправлять воспроизведённые дефекты в `src/ui/`, `src/platform/` (FR-001–008, SC-008/011).
- [ ] T127 Провести согласованные 10 usability сессий и зафиксировать фактические 9/10, ≤3 min и median ≥4/5 либо измеренные отклонения по `specs/001-git-desktop-client/quickstart.md`. Проверка SC-009 с реальными участниками требует их доступности.
- [ ] T128 Проверить `cargo fmt --all --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo build --locked --release` для `Cargo.toml` на Git 2.43 и актуальном стабильном Git for Windows. Выполнить весь Quickstart и SC-001–012. Проверить оба условия release отдельно: технические проверки и фактические пользовательские замеры, без предположения о выполнении недоступного теста.
- [ ] T129 Подготовить release ZIP с `target/release/codelore.exe`, `README.md` с проверкой внешнего Git/выбором git.exe и `THIRD_PARTY_NOTICES.txt`. Проверить запуск на чистом Windows профиле, фактический размер EXE и отсутствие Git/Rust runtime в поставке (ориентир ≤25 MiB из plan.md).
- [ ] T130 Зафиксировать результаты полного acceptance и замеров с окружением/версией Git в `specs/001-git-desktop-client/quickstart.md`. Проверить traceability FR-001–086, SC-001–012 и каждый US, оставшиеся проблемы явно указать перед release.

**Checkpoint**: Все функциональные истории и SC-001–012 подтверждены или измеренные отклонения рассмотрены перед релизом. Компактный ZIP запускается на чистом профиле с внешним Git.

---

## Dependencies & Execution Order

### Phase Dependencies

```mermaid
flowchart TD
    A[Phase 1 Setup] --> B[Phase 2 Foundation]
    B --> C[US1 Repository MVP]
    C --> D[US2 Files and Changes]
    D --> E[US3 Commit and remote]
    D --> F[US4 History and refs]
    E --> F
    E --> G[US5 Stash and advanced]
    F --> G
    G --> H[US6 Conflict resolution]
    H --> I[US7 Customization]
    H --> J[US8 Output and errors]
    I --> K[Phase 11 Release and acceptance]
    J --> K
```

- Phase 1 (T001–T007) — проверяемая среда, cargo и первый UI.
- Phase 2 (T008–T027) — обязательна для всех историй. Общие доменные типы, runner, worker, безопасный Output, настройки, viewports.
- Phase 11 (T121–T130) — после всех US. Обязательные тесты и измерения перед релизом.

### User Story Dependencies

| Story | Priority | Tasks | Prerequisites | Независимая проверка |
| --- | --- | --- | --- | --- |
| US1 | P1 | T028–T043 | T001–T027 | Два repo, текущая ветка, RnB/Files/Journal, внешнее refresh, restart, Clone/Init. |
| US2 | P1 | T044–T056 | US1 (snapshot, Files, selection) | Поиск clean, split partial staged, корректный hunk apply/stale. Индекс сверяется с Git. |
| US3 | P1 | T057–T068 | US1 + US2 (выбор пути и stage, общий runner) | Local remote fixture, commit index, Fetch/Pull/Push, отказ Push с сохранённым commit. |
| US4 | P1 | T069–T084 | US1 + US2 (historical Files/Changes). US3 для подтверждённого remote deletion/auth | Merge fixture, branch filters/parents, Log pinning, refs. Историю можно проверить независимо от сети. |
| US5 | P1 | T085–T095 | US3 (remote/commit), US4 (explicit refs/commit target) | Stash и advanced operations на подготовленных fixtures, in-progress detection, отмена. |
| US6 | P1 | T096–T105 | US5 (in-progress capabilities), US2 (diff/index), US4 (контекст) | Conflicted repo, Save/Mark Resolved, continue/abort, text and whole-side choices. |
| US7 | P2 | T106–T113 | US1–US6 (полный каталог модулей и команд) | Независимые layouts, кнопки/разделители, 20 restart/reset. |
| US8 | P2 | T114–T120 | US1–US6 (OperationEvent, action scopes и GitRunner) | Real success/failure, Copy/Clear, safe credentials, 30s delayed worker. |

Зависимость означает готовый общий контракт и проверяемый предшествующий результат.
Тест любой истории можно запустить на предоставленном Git fixture без прохождения
предыдущих сценариев в GUI. Полные US7/US8 разделяют `src/app/controller.rs`,
`src/ui/docking.rs` и `src/ui/shell/main.rs`. Общую интеграцию выполняют последовательно.
Основной порядок в таблице исключает одновременную правку одних файлов.

### Within Each User Story

Внутри каждой строки таблицы очереди группы выполняются слева направо. Знак
«+» обозначает один параллельный пакет: входные контракты и все предыдущие шаги
готовы, каждый исполнитель работает со своими указанными файлами. Обычный диапазон
без «+» выполняется по возрастанию ID. Все [P] относятся только к указанным пакетам.
Общие mod declarations и wiring вносятся после завершения пакета одной задачей.

| Phase | Dependency-ordered waves |
| --- | --- |
| Setup | T001–T005 → (T006 + T007) |
| Foundation | T008–T009 → (T010 + T011 + T012) → T013–T014 → (T015 + T016 + T017 + T018) → T019–T020 → (T021 + T022 + T023) → T024–T027 |
| US1 | (T028 + T029) → (T030 + T031) → T032–T034 → (T035 + T036) → T037–T038 → (T039 + T040 + T041) → T042–T043 |
| US2 | (T044 + T045) → T046 → (T047 + T048) → (T049 + T050) → T051–T052 → (T053 + T054) → T055–T056 |
| US3 | (T057 + T058) → (T059 + T060) → T061–T064 → (T065 + T066 + T067) → T068 |
| US4 | (T069 + T070 + T071) → T072–T073 → (T074 + T075 + T076) → T077–T078 → (T079 + T080 + T081) → T082–T084 |
| US5 | (T085 + T086) → (T087 + T088 + T089) → T090–T091 → (T092 + T093) → T094–T095 |
| US6 | (T096 + T097) → T098 → (T099 + T100) → T101–T105 |
| US7 | (T106 + T107) → T108 → (T109 + T110) → T111–T113 |
| US8 | (T114 + T115) → T116–T120 |
| Polish | (T121 + T122) → T123–T130 |

### Parallel Opportunities

- Setup/Foundational: T006/T007 могут измерять GUI и создавать Git fixtures одновременно. T010–T012 определяют независимые модели, T015–T018 создают внешние адаптеры,
  T021–T023 реализуют scheduler, persistence и theme.
- Независимые тестовые файлы в начале каждой истории позволяют заранее подготовить
  отдельные сценарии. После модели допустимо параллелить pure core, backend и виджеты
  согласно wave table. Git fixtures для параллельных задач имеют разные каталоги.
- Между историями допустимо предварительно разрабатывать отдельные тесты и
  isolated pure services при готовности их контрактов. Общие dispatch/controller,
  layout, git repository и toolbar integration выполняются в порядке таблицы.
- Разработка и тесты US7 и US8 могут идти одновременно в отдельных файлах,
  но интеграция Main/Log, настройка действий и регистрация модулей — последовательны.
  При работе одной командой использовать общий порядок ID.

---

## Parallel Examples by User Story

| Story | Example package after previous wave |
| --- | --- |
| US1 | T039 — RnB tree `src/ui/modules/rnb.rs`. T040 — Files `src/ui/modules/files.rs`. T041 — Journal `src/ui/modules/journal.rs`. |
| US2 | T049 — diff/parser `src/git/diff.rs`. T050 — whole-file actions `src/git/file_operations.rs`. |
| US3 | T059 — CommitRunner `src/git/commit.rs`. T060 — credential IPC `src/platform/credentials.rs`. |
| US4 | T074 — historical catalog `src/git/historical_files.rs`. T075 — graph lanes `src/history_graph/lanes.rs`. T076 — refs `src/git/ref_operations.rs`. |
| US5 | T087 — stash `src/git/stash.rs`. T088 — merge/rebase `src/git/merge_rebase.rs`. T089 — cherry-pick/revert/reset `src/git/commit_operations.rs`. |
| US6 | T099 — conflict stage loading `src/git/conflict.rs`. T100 — fragment/Result state `src/app/conflict_document.rs`. |
| US7 | T109 — layout menu `src/ui/shell/layout_menu.rs`. T110 — action catalog `src/app/action_catalog.rs`. |
| US8 | T114 — safe Output acceptance `tests/output_controller.rs`. T115 — delay/cancel acceptance `tests/responsiveness_integration.rs`. |

---

## Requirement Coverage

| spec.md | Задачи реализации и проверки |
| --- | --- |
| FR-001–008 (окна, контексты, layout, refresh, progress) | T024–T027, T037, T042–T043, T078, T082, T104–T105, T108–T113, T118–T120 |
| FR-009–017 (RnB, repositories, branches, tags, refresh) | T028–T038, T039, T042–T043, T070, T076, T081, T083–T084 |
| FR-018–026 (Files, search, metadata, split/historical) | T030, T034, T040, T044–T048, T053, T056, T072, T074, T082, T112–T113 |
| FR-027–034 (Changes, diff, hunk operations) | T044–T046, T049–T052, T054–T056, T077, T082 |
| FR-035–044 (Journal, Commit Info, Graph) | T031, T035, T041, T069, T071–T075, T078–T082, T084 |
| FR-045–047 (toolbar and configuration) | T026, T042, T055, T066, T083, T094, T106–T107, T110–T113 |
| FR-048–050 (Stage/Unstage/Discard) | T044, T050–T052, T055–T056 |
| FR-051–054 (Pull/Fetch/Push/Clone/Init) | T038, T057–T058, T060–T062, T064, T066–T068 |
| FR-055–057 (stash) | T085, T087, T092, T094–T095 |
| FR-058–062 (Commit) | T057, T059, T063–T065, T068 |
| FR-063–070 (advanced operations and recovery) | T086, T088–T091, T093–T095 |
| FR-071–078 (Conflict Resolution) | T096–T105 |
| FR-079–086 (Output, credentials, security, responsiveness) | T009–T027, T042, T057–T068, T091, T106, T114–T120, T125–T126 |

| Success criteria | Проверка |
| --- | --- |
| SC-001 | T006, T123–T124, T128–T130 |
| SC-002 | T043, T123–T124 |
| SC-003/004 | T056, T123–T124 |
| SC-005 | T084, T123–T124 |
| SC-006 | T056, T068, T084, T095, T122, T125, T128 |
| SC-007 | T105, T122, T128 |
| SC-008 | T113, T126, T128 |
| SC-009 | T127, T130 |
| SC-010 | T068, T095, T105, T120, T125, T128 |
| SC-011 | T120, T123–T124, T126, T128 |
| SC-012 | T016, T020, T060–T068, T120, T125, T128 |

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Завершить T001–T027: Windows toolchain, запуск natively, domain, runner, фоновые запросы, конфигурация.
2. Завершить T028–T043: репозитории, активный context, RnB, первичный Files и Journal, Output, local Clone/Init.
3. Проверить US1 на двух временных репозиториях и замерить ready state. Это самостоятельный просмотрщик текущего состояния Git и первый демонстрируемый MVP.
4. Следующий полезный рабочий инкремент — US2 + US3 с изменениями, staging, коммитом и синхронизацией.

### Incremental Delivery

- US1 → US2 → US3: ежедневный локальный и сетевой цикл.
- US4: история, ветки и теги.
- US5 → US6: расширенные операции и разрешение конфликтов.
- US7 → US8: персонализация, полноценная диагностика.
- Polish: полный регресс, performance измерения, usability сценарии и Windows ZIP.

На каждом checkpoint: пройти собственные integration/acceptance tests и уже
реализованные зависимые сценарии. При недоступном оборудовании или участниках для
SC-009 задокументировать фактический blocker и оставшийся критерий.
Последовательность приоритетов не сокращает утверждённый объём первого релиза.

### Parallel Team Strategy

После foundation можно выполнять группы из таблицы waves независимыми работниками
в отдельных исходных файлах. После каждого пакета один интеграционный шаг привязывает
результат к общим контроллерам, выполняет cargo checks и тестирует связанный сценарий.
Для Git операция строго ограничивается выбранным repository. Тесты используют отдельный
temporary repository. Сохранить common_git_dir serialization для всех mutation flows.

---

## Implementation checkpoint (2026-12-18)

Создана запускаемая начальная сборка Windows. Проверены чтение репозиториев,
открытие/Init/локальный Clone, сохранение списка, переключение контекста,
RnB, Files, Journal, базовый Output, обновление от watcher и нативные Main/Log.
Release EXE находится в `target/release/codelore.exe`.

Проверка выполнена на реальных временных Git-репозиториях, включая нагрузочный
fixture. Результаты приведены в [quickstart.md](quickstart.md). В текущем
инкременте используется JSON-профиль с сериализацией DockState в RON.
Зависимость sha2 отложена до реализации content token в US2, чтобы не включать
неиспользуемую библиотеку в текущую сборку.

Функциональный просмотрщик доступен, однако полное завершение T001–T043 ещё
требует закрытия оставшихся инфраструктурных задач: расширенной отмены процессов,
параллельного scheduler, полной модели/валидации preferences, формальных UI
проверок DPI/IME/RDP и дополнительных edge-case тестов. Эти задачи оставлены
открытыми. Историческое чтение файлов, diff, staging/commit и сетевые/расширенные
операции будут реализованы в последующих историях. Кнопки незавершённых операций
отключены в интерфейсе.

## Notes

- Все 130 задач изначально открыты. Отметить задачу только после реализации и проверки её результата.
- Scope определяется [spec.md](spec.md) и конституцией. Технологии и ограничения — [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md) и [contracts](contracts/).
- Подготовка среды и фактическое прохождение критериев будут частью реализации, а не считаются результатом генерации списка.
- Все контрольные шаги должны использовать реальные состояние Git и измеримые критерии. Результаты не заменяются предположениями.

