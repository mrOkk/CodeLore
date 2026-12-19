# Git integration contract

Версия протокола приложения — 1. Git for Windows 2.43+.
Команды ниже — шаблоны аргументов, передаваемых процессу Git. Они не являются
строками для выполнения shell. Git — источник истины. См. [research.md](../research.md),
[data-model.md](../data-model.md) и [ui.md](ui.md).

## 1. Runner и выбор executable

- GitExecutable: canonical PathBuf, version, capabilities. При запуске проверить
  сохранённый путь, Git в PATH, стандартный Git for Windows. Если отсутствует либо
  версия ниже минимальной, пользователь выбирает git.exe или видит инструкцию установки.
  Выбранный путь проверяется `git --version`. UI конфигурации остаётся доступным.
- GitRunner: run(Query/OperationSpec) → stream of redacted events + typed outcome.
  Операции имеют repo_id, recognised worktree path (или approved clone/init target),
  argv: Vec<OsString>, input bytes optional, environment overrides, cancellation token.
- Использовать абсолютный git.exe, process::Command и current_dir; при необходимости
  `git --literal-pathspecs` перед подкомандой. Пути после `--` или через
  `--pathspec-from-file=- --pathspec-file-nul` только в поддерживаемых командах.
  Для ref, revision, remote selector — проверка допустимого типа/имени и разрешение OID,
  исключение значения начинающегося с опции. Для поддерживаемых команд применять
  option terminator/--end-of-options. URL и destination передаются отдельными аргументами.
- Не наследовать случайные GIT_DIR, GIT_WORK_TREE, GIT_INDEX_FILE и другие переменные
  переадресации репозитория; сохранить легитимные пользовательские настройки и auth.
  Не использовать shell, cmd, powershell для запуска Git.
- При машинном чтении `--no-pager`, отключение цвета, формат с разделителями.
  Не менять Git config пользователя ради парсинга. Для read-only команд с optional locks
  выключить их; для изменяющих использовать штатные locks. Локализованный текст
  ошибки предназначен человеку, структура результата определяется парсером/статусом.
- Две трубы читаются одновременно, stdout машинных данных разбирается в bytes;
  stderr для прогресса/диагностики. При машинном отказе parser error с безопасным Output.
  Секреты маскируются до публикации; превышение лимита оставляет явный marker truncation.
- Лимиты начальные: максимум 4 процесса запросов одновременно глобально,
  1 изменяющая операция на common_git_dir, запросы истории с bounded очередью страниц,
  приоритет status/selected diff над фоновой историей; не блокировать UI.
- Проверка наличия/типа репозитория и разрешение git-dir, git-common-dir через rev-parse.
  Worktree поддерживается корректным разрешением metadata, хотя GUI управления worktree
  вне первого релиза. Репозиторий bare отклоняется с понятной причиной в рабочем UI.

## 2. Read operations

| Query | Команда/набор команд | Результат и условия |
| --- | --- | --- |
| Discover | rev-parse --show-toplevel, --absolute-git-dir, --git-common-dir (absolute path format), --is-bare-repository | Canonical identity; для отсутствующего/недоступного выдавать typed error. |
| Head/status | status --porcelain=v2 -z --branch --show-stash --untracked-files=all | Разобрать # branch.oid/head/upstream/ab, типы 1/2/u/?; запись 2 включает второй NUL-terminated путь. Неизвестные header пропускаются. |
| Refs | for-each-ref --format с явными разделителями по refs/heads, refs/remotes, refs/tags | RefKind, fullname, target/peeled OID, symbolic target, upstream, отслеживание. |
| Remotes | remote, конфигурация remote.* через безопасный формат | Имя, замаскированные адреса; никакого сетевого запроса для чтения. |
| Stashes | stash list --format с явными разделителями hash, selector, subject, epoch | Перед apply/drop перечитать. |
| Catalog | ls-files -z --cached --others --exclude-standard --deduplicate | Unique paths всех tracked и untracked non-ignored. Рабочие deletions из status тоже включить. |
| Historical paths | ls-tree -r -z <commit> | Имена из дерева, режимы, oid; lazy metadata. |
| Historical changes | diff --name-status -z --find-renames <parent> <commit>; root: diff-tree --root --no-commit-id -r --name-status -z <commit> | Status, rename source/dest; смена родителя меняет key. |
| History | log --topo-order; формат с OID, parent OIDs, author, epoch, subject; roots resolved | Поток с bounded batches, один процесс на запрос. File history ограничен выбранным путем, отдельный режим. Пустой HEAD обработать до запуска. |
| Commit details | show -s --format=<explicit fields> <oid> | Полное сообщение и metadata. Родители из Git, дети из reverse edges loaded graph. |
| Working diff | diff --no-ext-diff --no-textconv --no-color --full-index -- <path> | index ↔ worktree; renamed metadata отдельно. Для untracked подготовить patch add путем контролируемого diff --no-index с null source, проверив пути. |
| Staged diff | diff --cached --no-ext-diff --no-textconv --no-color --full-index -- <path> | HEAD ↔ index, включая unborn HEAD. |
| Historical diff | diff <parent> <commit> -- <paths>; root via diff-tree --root ... -p | Отображение parent selection, rename includes both paths. |
| Object | cat-file -t/-s/blob <oid>, при профиле --batch | Validate oid; immutable result. |
| LFS | check-attr -z filter --stdin | Значение filter=lfs и unknown. Не запускает LFS transfer. |
| Conflict stages | ls-files -u -z -- <path>; cat-file blob <oid> | Parse mode/oid/stage/path, отсутствующая версия обозначена. |
| Operation state | rev-parse --git-path <metadata name>, проверка путей и status | Merge/rebase/sequencer/unmerged с подходящими capabilities. |

Числа, даты и OID читаются из машинных форматов. Git log формат использует поля
с NUL-разделителями и проверяемые границы записей, не парсит сообщения как независимые
строки. Полный текст коммита может содержать переводы строк. Исторический граф
должен проверить реальную достижимость родителя из выбранной области. При ограничении
истории края/невыгруженные связи обозначаются. Путь для UI декодируется отдельно
с указанием невозможности представления, когда это требуется; байты команды сохраняются.

## 3. Write operations

| Intent | Git argv pattern | Preconditions / postconditions |
| --- | --- | --- |
| Init | init --initial-branch=<name> -- <target> | Явный target, проверка parent и existing repo; открыть созданный репозиторий после успеха. |
| Clone | clone -- <source> <target> | Explicit source/target, auth, scope; при ошибке сообщить результат и не добавлять неполный путь автоматически. |
| Stage file | add -- <paths> | Выбранные paths, включая удаления; после успеха обновить index/worktree status. |
| Unstage file | restore --staged -- <paths> | Для unborn HEAD выполнить git rm --cached -- <new staged paths> без удаления worktree. Сверить состояния; при отказе показать причину. |
| Discard worktree file | restore --worktree -- <paths> | Источник — индекс. Для untracked удаления отдельный явный выбор/подтверждение, исключительно конкретные пути. |
| Discard staged changes | restore --staged -- <paths> | Явный scope; полный сброс индекса и worktree, если выбран отдельный подтверждённый режим, реализуется Git restore с обоими флагами и HEAD после проверки. |
| Commit | commit --file=- | Сообщение в stdin. Коммитит актуальный индекс, перед выполнением сверить scope. Успех подтверждается exit+HEAD. |
| Commit & Push | Commit → Push | Один composite result. Push не вызывается при ошибке commit. |
| Fetch | fetch <remote> | Разрешённый remote, no checkout. |
| Fetch All | fetch <remote> для каждого выбранного из актуальных remotes | Один родительский статус, результат по remote. Fetch does not integrate. |
| Pull | pull --no-rebase либо --rebase <remote> <branch> | Выбраны strategy и upstream. Перед началом проверить current branch & status. |
| Push | push [--set-upstream] <remote> <explicit refspec> | Ordinary push, destination resolved; без force. |
| Save Stash | stash push [-u] [-m <message>] | Явный include untracked. Не парсить вывод как status. |
| Apply Stash | stash apply <current selector/OID> | Повторно сверить выбранный oid. Запись сохраняется. |
| Drop Stash | stash drop <current selector> | Подтвердить выбранный объект; селектор перепроверить до команды. |
| Create Branch | branch <validated name> <resolved start oid> | Проверить имя Git, существование; no checkout автоматически. |
| Switch Branch | switch <validated local branch> либо switch --detach <tag/oid> | Не использовать force; для тега detached confirmation. Tracking branch через switch --track -c с валидированными ссылками. |
| Delete Branch | branch -d -- <name> | Без принудительного удаления по умолчанию, current branch protected; если отказ из-за unmerged, показать причину. Remote deletion только отдельным подтверждённым push --delete. |
| Create Tag | tag <validated name> <oid> | Lightweight tag; existing tag не переписывается. |
| Delete Tag | tag -d -- <name> | Remote отдельно через push с соответствующим полным refs/tags refspec. |
| Merge | merge --no-edit [--ff-only] <oid> | Стандартный Merge или FF only. Проверить исходную/текущую branch и наличие unresolved state. |
| Rebase | rebase <target oid> | Explicit target, rewriting confirmation, stage-specific conflicts. |
| Cherry Pick | cherry-pick [ -m <parent-number> ] <oid>… | Ordered IDs, mainline для merge. Если различаются mainline choices — серия явных подэтапов; ошибки с частичным результатом. |
| Revert | revert --no-edit [-m <parent-number>] <oid> | Создаёт отменяющий коммит, сохраняет исходный. |
| Reset | reset --soft/--mixed/--hard <oid> | Проверенный режим и scope; destructive Hard explicit confirm. |
| Continue | merge --continue / rebase --continue / cherry-pick --continue / revert --continue | Согласованные operation state и resolved index; в случае сообщения редактор управляется клиентом/явным workflow. |
| Skip | rebase --skip или применимый sequencer skip | Показывать только если тип операции поддерживает. |
| Abort | соответствующая команда --abort | Только подтверждённый state/operation. |
| Mark Resolved | add -- <path> либо rm -- <path> | Сохранённый Result, проверенные stages, intentional deletion. После успеха проверить absence unmerged. |

Квадратные скобки обозначают опциональные аргументы контракта, не передаваемые
буквально. Неизвестный target, старая версия, dirty precondition или защита Git
дают явный отказ/обновление. Формы, поддержка и семантика тестируются на 2.43+.

## 4. Hunk apply protocol

1. Snapshot diff получен из Git, выбранный hunk принадлежит его file header.
   Патч содержит байтовый context, правильные ranges и сведения newline.
   Для new file или deleted file conversion корректно формировать file header/hunk,
   частичный Stage/Unstage нового файла/удаления проверяется на отдельных fixture;
   при неоднозначной форме отключать действие с объяснением.
2. Worker получает эксклюзивный доступ к mutation scope, сверяет HEAD/index/worktree
   content token. Если актуальность потеряна, вернуть StaleSelection + fresh diff.
3. Git apply --check с тем же target (cached/reverse) и patch.
4. Stage: apply --cached; Unstage: apply --cached --reverse; Discard: apply --reverse.
   Передать patch через stdin, не использовать --reject/--3way.
5. Перечитать статус, index/blob и diff. Проверить что эффект соответствует ожидаемому
   изменению. Внешняя гонка может привести к отказу Git или устареванию — избежать
   повторной записи, сообщить и обновить.
6. For rename/binary/mode-only/unsupported patch: операция hunk unavailable; предлагается
   полноценное действие, при этом программа сохраняет рабочее состояние.

## 5. Конфликт, auth и отмена

Result save является отдельной локальной записью, с перепроверкой stages/worktree.
Заменять файл атомарно в том же каталоге с сохранением допустимого режима;
не следовать неожиданному symlink/reparse point и не обходить границы репозитория.
Для удаления используется явно выбранное действие. Mark Resolved отдельно вызывает Git.
После сохранения, mark/continue/abort обновить модели и список конфликтов.

Параметры credential helpers и SSH учитываются; Git Terminal prompt отключён.
Askpass helper принимает только nonce/challenge metadata через аргументы;
секрет передаётся через защищённый локальный IPC и возвращается Git.
Не сохранять raw credentials, заголовки авторизации или секреты из remote URL.
Событие auth содержит тип запроса и замаскированный endpoint; после отмены
пользователь видит AuthCancelled. Credential requests из разных операций раздельны.

Отмена контролируемого процесса через платформенный адаптер и ожидание
фактического завершения, затем refresh; при необходимости Git --abort — отдельная
типизированная команда. Успешный Git этап сохраняется. Код завершения, причины ошибки
и фактическое состояние имеют отдельные поля.

## 6. Error taxonomy и тестовый контракт

MissingGit, UnsupportedGitVersion, InvalidRepo, PermissionDenied, InvalidTarget,
StaleSelection, OperationInProgress, IndexLocked, AuthRequired/AuthCancelled,
NetworkFailure, RemoteRejected, GitFailed { code, safe_excerpt }, ParseFailed,
UnsupportedDiff, ConflictDetected, Cancelled.

Приёмка — реальные временные репозитории и локальные bare remote с
проверками index/worktree snapshots, refs/OIDs и hooks. Для ошибок аутентификации
и долгих операций можно использовать контролируемый fake credential helper/локальный
тестовый remote; fake runner применяется к UI state, не заменяя Git integration.
[Quickstart](../quickstart.md).
