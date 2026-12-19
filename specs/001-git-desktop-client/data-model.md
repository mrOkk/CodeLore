# Data model — CodeLore

Связано с [spec.md](spec.md), [plan.md](plan.md) и [контрактами](contracts/).
Имена ниже обозначают доменные типы Rust и их смысл. Формат хранения Git остаётся форматом Git.

## 1. Идентификаторы и контексты

| Тип | Поля и правила |
| --- | --- |
| RepositoryId | Стабильный ID известного репозитория в настройках. Сопоставляется с нормализованным путём рабочего дерева и git-dir; один Git-worktree имеет один ID. Идентичность не определяется отображаемым именем. |
| RepoPath | Относительный к рабочему дереву или дереву коммита путь в собственном представлении ОС; сохраняет пробелы и Unicode. Запрещены абсолютные пути, выход за корень и подстановка в shell. Представление для UI отдельно от пути для Git. |
| ObjectId | Полный ID Git-объекта: 40 hex (SHA-1) или 64 hex (SHA-256), в JSON — строка. Сокращение только для отображения. |
| RefName | Полное имя refs/heads/…, refs/remotes/…, refs/tags/… либо специальный HEAD. Различается с текстовым отображаемым именем. Для изменения имя проверяет Git; аргументы передаются отдельно. |
| WindowId | ID открытого Main, Log или Conflict. Только живые окна используют временный ID. |
| SnapshotVersion | Монотонный номер версии состояния конкретного RepositoryId. Не равен времени изменения файлов. |
| RequestId / OperationId | Уникальные ID сеансов запросов и Git-операций; связывают события, журнал и результаты. |

## 2. Repository и снимки состояния

**RepositoryRecord (persisted)**: id, display_name, worktree_path, git_dir, common_git_dir,
last_opened_at, availability, pull_strategy (Merge/Rebase), optional preferred_remote.
Git-директории перепроверяются Git при каждом открытии. Доступность не считается постоянным фактом.

**RepositorySnapshot (memory)**: repo_id, version, head (Unborn | Branch { name, oid } |
Detached { oid }), upstream, remotes, refs, stashes, status_summary, active_operation,
refresh_state, captured_at.

- Remotes: name, URL для отображения с маскированием, fetch/push capability.
- Refs: kind, full_name, target_oid, peeled_oid при аннотированном теге, optional upstream.
- StashEntry: repo_id, stash object_id, ref selector на момент чтения, subject, timestamp.
  Перед Apply/Drop разрешить селектор заново и сверить object_id, чтобы изменение порядка stash было безопасно.
- ActiveOperation: Idle | Merging | Rebasing | CherryPicking | Reverting |
  UnmergedOther. Атрибуты: наличие unmerged entries, continuation/skip/abort capabilities,
  сообщения, идентификатор известной операции.

Состояния refresh: Empty → Loading → Ready либо Error; Ready → Refreshing → Ready/Error.
В Error предыдущий снимок можно отображать со статусом устаревания, но команда,
привязанная к устаревшему изменяемому объекту, перепроверяет фактическое состояние.

RepositorySnapshot принадлежит repo_id и публикуется атомарно; дочерние модули
получают ссылки на тот же снимок. При отсутствии доступного репозитория снимка нет.

## 3. Files и поиск

| Тип | Поля |
| --- | --- |
| FileEntry | repo_id, path, previous_path, status_index, status_worktree, conflict_stages, rename_kind, modes, object_ids, size?, changed_at?, lfs_status?, tracked. |
| FileIdentity | repo_id + path + context (WorkingTree или Historical { commit, parent }). |
| FileRowId | FileIdentity + group (Combined, Staged, Unstaged, Clean). |
| FileView | source_version, context, query, grouping_enabled, sort, preferences, selected_rows. |
| HistoricalFile | commit_oid, parent_oid?, current_path, old_path?, status, object_ids/modes текущей и предыдущей версий. |
| FileCatalog | repo_id, paths_snapshot_version, tracked/untracked paths, canonical total of unique paths. |

- Статусы двух осей Git независимы. StageState (Clean, Staged, Unstaged, Partial, Conflict) вычисляется.
- Стадии конфликта index 1/2/3 — Base/Ours/Theirs с mode/oid или отсутствием значения.
- При объединённом представлении один путь — одна строка. В разделённом представлении partial создаёт две строки.
- Hidden = размер множества доступных уникальных путей минус уникальные видимые пути. Пустой фильтр скрывает clean.
- Каталог отслеживаемых и неигнорируемых untracked путей не включает содержимое файлов.
- Метаданные подгружаются лениво для страниц и видимых строк; отсутствие данных обозначается явно.
- Search по имени на снимке без обхода диска на каждое нажатие, результат имеет поколение запроса.

## 4. Дифф и гранулярные операции

**DiffKey**: repo_id, path, optional old_path, comparison (HeadToIndex | IndexToWorktree |
ParentToCommit { parent: Option<ObjectId>, commit: ObjectId }), source_revision,
content_token. **DiffDocument**: key, metadata, optional binary/large/unsupported reason,
hunks, line_alignment, size, completeness. **Hunk**: HunkId, old/new ranges,
old/new text bytes, context lines, patch offset, display lines.

content_token включает идентичность фактических исходных версий (HEAD/объект индекса
и digest рабочей версии для операции, которая зависит от рабочей версии).
HunkId уникален в границах DiffKey, никогда не переносится на обновлённый diff.
PatchIntent: repo_id, diff_key, hunk_id(s), action, preview, confirmation?,
request_id. Обязательны повторная проверка токена и применимости непосредственно
перед изменением индекса/рабочего дерева. Неподдерживаемый patch не запускается.
Нельзя выводить команды Git из произвольного текста диффа.

В историческом режиме DiffDocument неизменяем. Parent=None означает корневое сравнение
с пустым деревом. Для нескольких родителей отдельный ключ на выбранного родителя.

## 5. History, Journal, Graph

- CommitRecord: oid, parents (ordered list), author_name, author_email, author_timestamp,
  committer_timestamp, subject, body, refs. Поля сообщения загружаются по требованию.
- HistoryQuery: repo_id, selected_ref_oids, optional file_path, request_id, limit.
- HistoryBatch: query_id, order (topological/date), commits, terminal flag, source_generation.
- ReverseEdges: parent_oid → множество известных child_oid. Это индекс загруженной
  области истории, а не утверждение о всех достижимых потомках.
- GraphState: selected_refs, pinned_head, selected_commit?, selected_parent?,
  visible_range, lanes, continuation markers, loaded_count, completeness.
  LaneRow: oid, lane, edges (from/to lane, parent_oid), ref labels.
- Порядок задаёт Git; алгоритм раскладки распределяет активные линии и сохраняет
  линии через границу страницы. Общий ObjectId встречается один раз.
- При изменении фильтра веток создаётся запрос с новым request_id, предыдущий
  поток игнорируется или отменяется. Текущий HEAD закреплён, даже detached.
- CommitInfo использует все родители выбранного коммита; для частичного индекса
  потомков показывается признак неполноты.

## 6. Коммит и пользовательские настройки

**CommitDraft (persisted)**: repository_id, message, modified_at.
Сохраняется с debounce вне UI-потока. Очищается при подтверждённом успешном commit,
даже если последующий Push не удался. Ошибка commit сохраняет сообщение.

**PreferencesDocument (persisted, schema_version)**:

- repositories, last_active_repository_id, window_geometry per window type;
- MainLayout, LogLayout (цепочки/split nodes/tab leaves, ratio, module IDs);
- table_preferences keyed by Main/Log and context, column ID/order/width/visibility,
  sort key/direction, grouping_enabled;
- toolbar_layout (ordered ActionId or SeparatorId), theme, selected Git executable path;
- commit_drafts.

Настройки имеют независимые defaults, schema migration, проверку устойчивых ID,
диапазона размеров, дубликатов колонок и некорректных split ratio. Хранение целого
документа атомарно в каталоге данных пользователя, резервная копия последнего
валидного состояния. Повреждённые части восстанавливаются стандартными значениями.
Положение окна при недоступном дисплее корректируется до видимой области.

## 7. Конфликты

ConflictSession: repo_id, session_id, operation_kind, paths, current_path,
snapshot_version, index_stages, source_version, result_draft, dirty, save_state.
ConflictSource: Optional Blob (oid, mode, bytes, label) per Base/Ours/Theirs.
ConflictBlock: id, range in each input/result, disposition (Unresolved, Ours, Theirs,
Manual), marker/context fingerprints. Отсутствующие версии явно представлены.

| Переход | Условие |
| --- | --- |
| Loaded → Edited | Выбор фрагмента или ручная правка Result. |
| Edited/Loaded → Saving | Перед записью сверены стадии индекса и версия рабочего файла. |
| Saving → Saved | Запись успешна, результат перечитан. Стадии конфликта ещё сохраняются. |
| Saved → MarkingResolved → Resolved | Пользователь подтвердил при необходимости маркеры; Git stage/remove прошёл, unmerged entries отсутствуют. |
| Saving/MarkingResolved → Error | Неприменимость, внешнее изменение или ошибка. Черновик сохраняется. |
| Edited → Reloaded/Closed | Только после выбора сохранения или явного отказа от черновика. |

Save и Mark Resolved — отдельные действия. Смена стадии индекса внешним процессом
делает сессию устаревшей до обновления. Для бинарных и delete/modify конфликтов Result
представляет выбор версии/удаления, текстовые фрагменты недоступны.
Имя Ours/Theirs относится к стадиям 2/3 Git; метки указывают фактический контекст rebase.

## 8. Операции

**GitOperation**: operation_id, repo_id, kind, immutable arguments, cwd, scope,
requested_at, started_at?, finished_at?, status (Queued, Running, Cancelling,
Succeeded, Failed, Conflicted, Cancelled), exit_code?, stage_results, error?, safe_output.

- Только разрешённые ActionId преобразуются в типизированные операции.
- Подтверждение связывается с immutable target и предварительно показанным эффектом.
- Очередь изменяющих операций эксклюзивна для соответствующего common_git_dir
  (включая связанные worktrees), чтение согласовано с поколением снимка.
- При любом завершении изменяющей операции инициируется принудительное обновление.
- Отмена не гарантирует отсутствие изменений. Status Conflicted определяется Git
  после завершения, а не только ненулевым кодом.
- Составная Commit & Push хранит результаты обоих этапов; повтор Push не создаёт коммит.

**OutputEntry**: operation_id, repo_id, timestamp, stream (stdout/stderr/status),
redacted_text, completion. Ограниченный журнал в памяти, отдельный лимит на одну
операцию и общий объём; при усечении видимое уведомление. Данные с credentials
не сохраняются в настройках, журнале или буфере копирования.

## 9. Владение данными и связи

```mermaid
erDiagram
    REPOSITORY ||--o{ REPOSITORY_SNAPSHOT : refresh
    REPOSITORY ||--o{ REF : contains
    REPOSITORY ||--o{ STASH : contains
    REPOSITORY ||--o{ FILE_ENTRY : contains
    COMMIT }o--o{ COMMIT : parents
    REF }o--|| COMMIT : points_to
    FILE_ENTRY ||--o{ DIFF : compared_as
    DIFF ||--o{ HUNK : contains
    REPOSITORY ||--o{ GIT_OPERATION : receives
    GIT_OPERATION ||--o{ OUTPUT_ENTRY : emits
    REPOSITORY ||--o{ CONFLICT_SESSION : owns
    REPOSITORY ||--o| COMMIT_DRAFT : owns
    WINDOW ||--o{ MODULE : lays_out
```

Git — единственный источник истины для содержимого и refs. Клиентские кэши можно
удалять или инвалидировать без изменения репозитория. UI хранит явные идентификаторы
и отображаемые значения, а не владение процессом Git или файловыми дескрипторами.
