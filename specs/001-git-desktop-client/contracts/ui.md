# UI contract

Связано с [spec.md](../spec.md), [data-model.md](../data-model.md).
Контракт наблюдаемого поведения desktop UI и границы между представлениями и core.

## 1. Окна и начальное расположение

Main (одно окно первого релиза):

```text
┌──────────────────── Toolbar ─────────────────────────┐
├────────────┬────────────────────┬─────────────────────┤
│ RnB        │ Files              │ Changes             │
│            ├────────────────────┤                     │
│            │ Journal            │                     │
├────────────┴────────────────────┴─────────────────────┤
│ Commit                           │ Output             │
└────────────────────────────────────────────────────────┘
```

Log — отдельный native viewport с контекстом фиксированного repo_id:

```text
┌───────────────────────────── Graph ────────────────────┐
│ Branches selector        │ Commit lanes + commit rows  │
├───────────────┬──────────┴────────┬────────────────────┤
│ Commit Info   │ Files             │ Changes            │
└───────────────┴───────────────────┴────────────────────┘
```

Conflict Resolution — отдельный native viewport, связанный с конкретной конфликтной сессией:
```text
┌────────────────── Path / operation / conflict num ─────┐
├─────────────────┬─────────────────┬────────────────────┤
│ Ours            │ Result          │ Theirs             │
│ read-only       │ editable        │ read-only          │
├─────────────────┴─────────────────┴────────────────────┤
│ Previous / Next | Take Ours | Take Theirs | Save       │
│ Mark Resolved | Continue | Abort (contextual)          │
└────────────────────────────────────────────────────────┘
```

Схемы определяют исходную компоновку, а не фиксированные размеры. Главное окно
компактное, масштабируется согласно DPI, расположение и размеры модулей настраиваются.
Log и Main имеют независимые layout и table preferences. Conflict не входит в docking.
Один Log на repo_id можно повторно активировать, сохраняя привязку к этому репозиторию.
Окно конфликта сохраняет конкретный repo_id/file при переключении Main.

## 2. Модули и служебные строки

| ModuleId | Заголовок/управление служебной строки | Основная область |
| --- | --- | --- |
| Repositories | Название, добавление репозитория/refresh | RnB дерево с раскрытием активного репозитория и refs |
| Files | Скрыто N, строка поиска, split staged toggle, настройка колонок | Виртуализированная таблица с состояниями и выбором |
| Changes | Имя, вид сравнения, unified/side-by-side, prev/next | Виртуализированные строки diff; кнопки hunk actions в контекстной области |
| Journal | История HEAD, refresh | Таблица коммитов; double-click opens Log |
| CommitInfo | Выбранный hash, copy, выбор родителя | Полный текст, by/date, parent/child links |
| Commit | Число staged-файлов | Message draft и Commit / Commit & Push |
| Output | Repository scope, clear/copy | Журнал с уровнем статуса и редактированными данными |
| Graph | Фильтр/очистка дополнительно отмеченных веток, статус загрузки | Слева дерево refs; справа строки истории и графовые линии |

Каждая панель использует compact header, состояния empty/loading/refreshing/error;
ошибки локального запроса появляются в соответствующей области, Output хранит
результат команды. Статусы не кодируются только цветом: текст/иконка и tooltip.
Меню и действия доступны с клавиатуры, у текста поддерживается копирование и IME.

## 3. Контексты выбора и маршрутизация

- MainSelection = { repo_id, file_row_ids, optional_commit_oid,
  active_context, snapshot_version }. При смене репозитория старая выборка не влияет
  на новые данные. Сбросить или восстановить только валидный выбор.
- LogSelection = { repo_id, history_query, selected_commit, selected_parent,
  historical_file_ids }. Выбор коммита обновляет CommitInfo и Files. Выбор
  родителя обновляет исторические Files/Changes. В историческом контексте
  Stage/Unstage/Discard через Files/Changes недоступны.
- ConflictSelection = { repo_id, session_id, selected_path, opened_revision }.
  Несохранённый Result блокирует автоматическую замену содержимого; при попытке
  покинуть файл доступны Save/Discard/Cancel.
- Каждому запросу соответствует RequestId и WindowId/контекст. Если ответ запоздал,
  он может обновить кэш неизменяемых данных, но не выбранные данные другой сессии.
- Выбор RnB-ветки показывает соответствующие действия, checkout только явной командой.
- Graph оставляет HEAD видимым, даже при добавлении/удалении фильтра ветки.
  Если выбранный commit не входит в область текущей загрузки, показать загрузку
  или очистить выбор без неверного отображения других метаданных.

## 4. Действия и их доступность

ActionId — единый каталог, используемый Toolbar и контекстными меню.
ActionDescriptor: id, label, icon, shortcut?, scope, availability reason,
requires_confirmation, optional dropdown variants. ToolbarLayout содержит стабильные
ActionId и SeparatorId. Перестановка UI не меняет обработчик команды.

| ActionId | Контекст | Ограничение/результат |
| --- | --- | --- |
| Pull / Fetch / FetchAll / Push | repository / remote as applicable | Предварительный выбор upstream при отсутствии; Fetch не меняет HEAD/worktree. |
| Commit / CommitAndPush | repository, staged scope | Commit only index; message validation; Push after success. |
| Stage / Unstage | working files or displayed hunk | Действует на выбранную ось и область. |
| Discard | working files/hunks | Confirm scope, stale diff check; default working tree → index. |
| SaveStash / ApplyStash / DropStash | repository or stash object | Apply сохраняет запись. Drop подтверждается. |
| Clone / Init / OpenRepository / Refresh / Log | applicable path or repository | Новая запись при успехе. |
| CreateBranch / SwitchBranch / DeleteBranch / CreateTag / DeleteTag | selected ref/OID | Явный target, remote deletion с подтверждением. |
| Merge / Rebase / CherryPick / Revert / Reset | repository + commit/ref | Явное направление и режим, destructive confirmations. |
| Resolve / Continue / Skip / Abort | active operation/conflict | Только поддерживаемый тип операции. |
| SetParent / CopyHash / ToggleBranch | historical context | Не изменяет Git. |

Каталог тулбара использует FR-047. Другие контекстные действия доступны в подходящем модуле.
Стандартный toolbar order: Pull (dropdown Fetch/Fetch All), Push, Commit, Stage, Unstage,
Discard, Save Stash, Apply Stash. Перетаскивание, добавление/удаление, разделители,
Save/Cancel/Reset. Поддерживаемые module IDs и action IDs валидируются при загрузке настроек.
При недоступности команды показывать disabled reason; команды разрешённого контекста
не должны отказываться из-за активной read-only операции другого репозитория.

## 5. Программная граница UI → Core

Типизированные сообщения (логический контракт Rust, не внешнее API):

- Query: OpenRepository / RefreshSnapshot / FileCatalog / Diff / History / CommitDetails /
  LoadConflict. Поля: repo_id, window_id, request_id, source_version, typed payload.
- Intent: ExecuteAction { action_id, target, expected_version, confirmation?,
  optional draft_or_selection }.
- QueryResult: { repo_id, request_id, generation, result }; полезная нагрузка Arc immutable.
- OperationEvent: Started | Output | Progress | Completed | RequiresCredential |
  SnapshotInvalidated, с operation_id и repo_id.
- CredentialDecision: { challenge_id, cancelled, secret input channel }.
- LayoutIntent: SetModuleLayout, SetColumns, SetToolbar, ResetLayout, PersistDraft.

UI передаёт намерение, отображает результат и периодически обрабатывает события из bounded queue.
Core проверяет применимость независимо от кнопки, защищает неизменяемый scope,
а UI не формирует строку shell. Ошибка подписки/канала отображается как сбой операции.

## 6. Приёмка

Таблицы фиксированной высоты строк отображают видимый диапазон и небольшую предзагрузку.
Построение длинного диффа/графа не выполняется в UI tick. После изменения данных
планируется repaint соответствующего окна. Идентификаторы строк стабильны между
кадрами. Проверки FR-001–008, FR-018–047, FR-071–078, SC-002–005, SC-008, SC-011.
