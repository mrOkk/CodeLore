# Quickstart — запуск и проверка CodeLore

Руководство к [plan.md](plan.md), [spec.md](spec.md) и [контрактам](contracts/).
Команды Cargo относятся к будущему исходному проекту и предназначены для выполнения
после реализации. Git-fixtures можно создать отдельно в временном каталоге.
Все команды ниже выполняются в PowerShell 7 на Windows.

## 1. Development environment и запуск

- Windows 10/11 x64, MSVC C++ Build Tools с Windows SDK.
- Rustup + Rust stable ≥1.95 (точная версия из rust-toolchain.toml после bootstrap).
- [Git for Windows](https://git-scm.com/downloads/win) ≥2.43, GCM/SSH для сетевых сценариев.
  В текущем окружении обнаружен Git 2.31.1, нужен апдейт; Rust отсутствует в PATH.

```powershell
rustc --version
cargo --version
git --version
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
cargo run --locked --release
```

Ожидается: приложение запускается напрямую, отображает доступный Main и предлагает
выбрать существующий git.exe (если не найден). Rust toolchain нужен только для сборки.
После сборки запускается target/release/codelore.exe. Release ZIP содержит EXE,
license notices и инструкцию установки внешнего Git.
При выбранном недопустимом Git показать путь, версию и возможность исправления.

## 2. Создать изолированные тестовые репозитории

Сценарий создаёт отдельный каталог с уникальным именем, не затрагивая текущий проект.

```powershell
$fixtureRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("codelore-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $fixtureRoot | Out-Null
$repo = Join-Path $fixtureRoot 'work'
$remote = Join-Path $fixtureRoot 'remote.git'
$other = Join-Path $fixtureRoot 'other clone'
git init --bare --initial-branch=main $remote
git init --initial-branch=main $repo
git -C $repo config user.name 'CodeLore Test'
git -C $repo config user.email 'codelore-test@example.invalid'
$initial = 1..30 | ForEach-Object { "line $_" }
Set-Content -LiteralPath (Join-Path $repo 'sample.txt') -Value $initial -Encoding utf8
Set-Content -LiteralPath (Join-Path $repo 'clean.txt') -Value 'clean' -Encoding utf8
Set-Content -LiteralPath (Join-Path $repo 'rename me.txt') -Value 'rename' -Encoding utf8
Set-Content -LiteralPath (Join-Path $repo '.gitignore') -Value 'ignored.txt' -Encoding utf8
git -C $repo add .
git -C $repo commit -m 'Initial fixture'
git -C $repo remote add origin $remote
git -C $repo push -u origin main
git clone $remote $other
git -C $other config user.name 'Other Test'
git -C $other config user.email 'other-test@example.invalid'

$edited = $initial.Clone()
$edited[1] = 'staged change'
Set-Content -LiteralPath (Join-Path $repo 'sample.txt') -Value $edited -Encoding utf8
git -C $repo add -- sample.txt
$edited[24] = 'unstaged change'
Set-Content -LiteralPath (Join-Path $repo 'sample.txt') -Value $edited -Encoding utf8
Set-Content -LiteralPath (Join-Path $repo 'новый файл.txt') -Value 'new' -Encoding utf8
Set-Content -LiteralPath (Join-Path $repo 'ignored.txt') -Value 'ignore' -Encoding utf8
git -C $repo mv -- 'rename me.txt' 'renamed file.txt'
git -C $repo status --porcelain=v2 -z --branch
```

Открыть work и other clone в RnB. Если команды Git возвращают ошибку, устранить
причину перед дальнейшим сценарием. Сохранять пути fixture для проверок ниже.
Не использовать реальные рабочие репозитории для destructive тестов.

## 3. Main, Files, Changes, Commit (US-1/2/3, FR-001–034, FR-048–062)

1. Запустить CodeLore. Проверить стандартные модули Main и обе записи RnB,
   активный repo/branch и переключение между репозиториями.
2. Выбрать work. Files содержит sample.txt с partial staged state, rename и
   новый Unicode файл. clean.txt скрыт, ignored.txt отсутствует.
3. Ввести clean, увидеть clean.txt. Очистить поле; файл скрыт снова.
   Включить разделение staged/unstaged, sample.txt показан дважды, счётчик
   по уникальным путям.
4. Выбрать staged row sample.txt, проверить HEAD → index. Выбрать unstaged row
   и переключить unified/side-by-side, увидеть только unstaged change.
5. Выполнить Stage hunk, проверить `git -C $repo diff --cached -- sample.txt`
   и `git -C $repo diff -- sample.txt`. Выполнить Unstage только что staged hunk,
   убедиться, что файл на диске сохранил обе правки, а индекс — первую правку.
6. Отменить unstaged hunk с подтверждением. Проверить содержимое sample.txt,
   staged diff и неизменность остальных путей.
7. Ввести сообщение, переключить репозиторий и вернуться, проверить черновик.
   Commit должен включать только staged paths. Сравнить
   `git -C $repo show --stat --oneline HEAD`, `git -C $repo status --short`.
8. Выполнить Push и Fetch из второго репозитория; его HEAD до Pull сохраняется.
   Выполнить Pull. Проверить refs с `git -C $other rev-parse HEAD`.
9. Проверить Commit & Push с ещё одним коммитом и намеренным отказом remote:
   например, создать divergent commits в двух клонах и отправить один первым.
   У второго commit succeeded, push failed, сообщение Output корректно разделяет этапы.
   Не повторять Commit. После штатного решения расхождения выполнить Push.

Расширенная проверка: мультивыбор, удалённые файлы, staged new file/unborn HEAD,
пустой repository, literal Unicode и special-character paths, stale diff после
внешнего изменения. В test suite сравнить file bytes и index OIDs до/после каждой операции.

## 4. Journal, Log и ветки (US-4, FR-035–044)

В отдельном свежем fixture или после согласования чистого worktree:

```powershell
git -C $repo switch -c feature
Set-Content -LiteralPath (Join-Path $repo 'feature.txt') -Value 'feature' -Encoding utf8
git -C $repo add -- feature.txt
git -C $repo commit -m 'Feature branch'
git -C $repo switch main
git -C $repo merge --no-ff --no-edit feature
git -C $repo tag fixture-v1
git -C $repo log --graph --oneline --all
```

В RnB отобразятся Local, origin, Tags, Stash; ветки видимы под соответствующими группами.
Дважды нажать merge-коммит в Journal; откроется отдельный Log из 4 модулей.
Graph содержит HEAD и выбранные ветки, общие вершины уникальны.
Включать и выключать feature, не переключая ветку рабочего дерева.
Сравнить parents выбранного merge-коммита с `git -C $repo show -s --format=%P HEAD`.
Сменить родителя, проверить исторические Files/Changes через git diff parent HEAD.
Выбрать root commit, проверить empty-tree diff. Проверить history конкретного файла.
Switch Main на other clone — открытый Log остаётся привязан к work.

В RnB дополнительно создать/удалить тестовую ветку и тег через UI, переключиться на
ветку и обратно, проверить detached HEAD при checkout тега и отмену удаления текущей ветки.

## 5. Advanced operations, stash и Conflict Resolution (US-5/6)

Создать независимый конфликтный репозиторий:

```powershell
$conflictRepo = Join-Path $fixtureRoot 'conflict'
git init --initial-branch=main $conflictRepo
git -C $conflictRepo config user.name 'CodeLore Test'
git -C $conflictRepo config user.email 'codelore-test@example.invalid'
$conflictFile = Join-Path $conflictRepo 'conflict.txt'
Set-Content -LiteralPath $conflictFile -Value @('before','base','after') -Encoding utf8
git -C $conflictRepo add .
git -C $conflictRepo commit -m 'Base'
git -C $conflictRepo switch -c theirs
Set-Content -LiteralPath $conflictFile -Value @('before','theirs','after') -Encoding utf8
git -C $conflictRepo add .
git -C $conflictRepo commit -m 'Theirs'
git -C $conflictRepo switch main
Set-Content -LiteralPath $conflictFile -Value @('before','ours','after') -Encoding utf8
git -C $conflictRepo add .
git -C $conflictRepo commit -m 'Ours'
```

1. Открыть conflict в CodeLore, выполнить Merge branch theirs. Files — conflict.
2. Открыть Resolve. Ours содержит ours, Theirs — theirs, Result — конфликтную версию.
   Выбрать фрагмент Theirs, затем вручную изменить строку Result.
   Нажать Save: `Get-Content -LiteralPath $conflictFile` совпадает с Result,
   `git -C $conflictRepo ls-files -u` ещё содержит stages.
3. Mark Resolved: ls-files -u пуст. Continue: новый merge-коммит, статус чистый.
4. Повторить на новом fixture, выбрать Abort и проверить возврат к исходной
   истории и worktree. Повторить для Rebase, Cherry-Pick, Revert, включая
   конфликт с отсутствующей стадией и бинарным файлом. Проверить restart
   во время conflict, отмену несохранённого Result, внешнее изменение файла.
5. На отдельных throwaway репозиториях выполнить Soft/Mixed/Hard Reset.
   Сравнить HEAD, cached diff, working diff до и после — исключительно согласно
   выбранному режиму. Hard подтверждается.
6. Создать stash с untracked files, применить к чистому дереву.
   `git stash list` показывает сохранённую запись. Drop — только после confirmation.
7. Для смены branch/tag, merge/rebase/cherry-pick/revert/reset дополнительно
   проверять rejected preconditions, незавершённую операцию и отсутствие
   непредусмотренных изменений других файлов.

## 6. Layout и Output (US-7/8)

- Включить Graph и Commit Info в Main, переместить/изменить размер Files,
  настроить колонки, изменить Log независимо.
- Toolbar: добавить Merge, Reset, разделитель; убрать Push, переставить кнопки.
  Перезапустить 20 раз по сценарию SC-008; сравнить параметры. Восстановить Main,
  проверить неизменный Log.
- Выполнить успешную и отклонённую Git-команду. Output показывает scope,
  аргументы, код, sanitized result. Copy и Clear работают.
- Имитация отказа credentials/сети и 30-секундного subprocess: UI не блокируется.
  Тестовые секреты не должны попасть в журнал, копирование или сохранённые настройки.
- Проверить missing Git, stale selection, индекс занят внешней Git-командой,
  состояние после внешнего изменения и корректную возможность Retry/Refresh.

## 7. Performance validation

Сценарий performance harness должен создаваться на этапе реализации,
встроить в benches/scenarios.rs запуск контролируемого fixture:
20 000 tracked paths, 200 changed paths, 50 refs branches и минимум 50 000 commits.
Генерация возможна через Git fast-import для ускорения setup. Параметры фиксируются
seed и manifest, fixture не входит в release. Замеры только на release build.

После создания harness запустить `cargo bench --bench scenarios` в проекте,
либо документированный эквивалент из реализации. Для native UX использовать
Windows fixture и записать время от старта до ready, выбора до repaint и
ввода до видимого результата через инструментированные события.
Отдельно фиксировать app WorkingSet64, private memory и peak child process tree,
размер EXE. SC-001–005 и SC-011 имеют условия в spec, повторности 20/100,
а p95 рассчитывается из всех значений с той же методикой для сравнения.

Пример проверки памяти живого процесса, после стабилизации Main:

```powershell
Get-Process -Name codelore | Select-Object Id, WorkingSet64, PrivateMemorySize64, PeakWorkingSet64
Get-Item -LiteralPath 'target/release/codelore.exe' | Select-Object Name, Length
```

| SC | Метод подтверждения |
| --- | --- |
| SC-001 | 20 холодных запусков в Windows, p95 ≤3 s, idle app ≤250 MB. |
| SC-002 | 20 открытий benchmark repo, p95 ready status ≤2 s. |
| SC-003 | 100 непустых/очищенных запросов имени, p95 ≤200 ms. |
| SC-004 | 100 смен selection/репозитория, p95 ≤100 ms; 100 KiB diff ≤500 ms. |
| SC-005 | Первая страница ≥100 коммитов в ≤2 s, responsive branch toggle. |
| SC-006/007 | Все assertions из Git integration и conflict tests. |
| SC-008 | 20 перезапусков и восстановление layout. |
| SC-009 | 10 пользователей: ≥9 успешно выполняют workflow ≤3 min; медиана ≥4/5. |
| SC-010 | Негативные fixture тесты с правильным состоянием, Output и дальнейшим действием. |
| SC-011 | 30-s delayed job, 100 permitted interactions, p95 ≤100 ms. |
| SC-012 | Fixture secrets: ни одного раскрытия в выводе и clipboard. |

Результаты сохраняются с OS/CPU/GPU/RAM/Git версией и конфигурацией окон.
При невыполнении порога локализовать subprocess, parser, graph/diff layout,
draw, font load, allocation; оптимизировать подтверждённое узкое место.
Техническую причину и фактические значения фиксировать перед изменением любого SC.

## 8. Release gate

Запуск в Windows с Git 2.43 и актуальным стабильным Git, cold/missing-Git scenario,
встроенные unit/integration checks, native three windows, drag docking,
clipboard/IME/кириллица, DPI и RDP. Повторить основные сценарии на чистом профиле.
Компактный EXE не требует Rust/Cargo на компьютере пользователя.

## Результаты начального инкремента (2026-12-18)

- Windows x64, Rust 1.100.1, Git 2.56.0.windows.4, Glow, egui/eframe 0.38.1.
- Release build успешно завершена. 13 тестов прошли с реальными временными
  репозиториями, проверены статус и частичный staging, rename, Unicode, Journal,
  Clone/Init, сохранение/восстановление настроек, переключение контекста и watcher.
- Нативные Main и Log проверены визуально с отдельным fixture. Выявленные
  ошибки пропорций и сериализации layout исправлены.
- Startup benchmark, 20 чистых профилей: p95 319 мс; working set 72.1–78.5 МиБ;
  private memory 65.7–76.7 МиБ; размер EXE 9.6 МиБ. Измерения относятся к
  пустому профилю, полной проверкой SC-001 на контрольном репозитории не являются.
- Отдельный release-тест `cargo test --release --locked --test performance_smoke -- --ignored --nocapture`
  создал 20 000 tracked paths, 200 modified paths, 50 local branches и 50 000 commits.
  Двадцать измерений discovery и refresh дали p95 1022 мс (диапазон 932–1109 мс).
  Все проверки числа изменённых файлов, размера каталога и числа веток прошли. Это измерение
  уровня бэкенда, время UI до видимого обновления нужно измерить отдельно.
- Формальная нагрузочная матрица, проверка SC-001 с открытым репозиторием и сценарии
  редактирования Git остаются в задачах следующих инкрементов.
## Результаты расширенного инкремента (2026-12-19)

Реализованы рабочий и staged diff, частичные изменения, локальные и сетевые операции Git, история и граф веток, операции над ветками и тегами, stash, расширенные команды, восстановление операций и трёхпанельное разрешение конфликтов. Добавлены настройки тулбара, видимости и размещения модулей, независимый Reset Layout для Main и Log, вывод команд с фильтрацией по репозиторию.

Автоматические сценарии используют временные Git repositories. Проверены изменения файлов, частичный staging, устаревшие selection и diff token, untouched paths, commit только staged файлов, локальные Push/Fetch, credential IPC, исторический root diff и merge edges, защита текущей ветки от удаления, stash с untracked, Rebase, Cherry-Pick, Revert, Reset Soft/Mixed/Hard, отдельные Save/Mark Resolved, modify/delete и Abort, сохранение порядка toolbar/separators за 20 циклов сериализации, redaction и очистка Output по репозиторию. Обнаруженное поведение `git stash push --include-untracked` с глобальным `--literal-pathspecs` устранено, добавлена проверка чистоты рабочего дерева сразу после Save Stash.

Промежуточный тест (20 cold launches) показал p95 310 мс, working set 70.6–71.0 МиБ, private memory 65.3–67.2 МиБ, EXE 11.1 МиБ. Параллельный нагрузочный прогон показал status p95 2231 мс, search model p95 45.27 мс, graph first page p95 517 мс и 100 KiB diff p95 970 мс. После замера исключён повторный обход untracked в `ls-files` и ограничен статус для обычного diff выбранным путём. Остальные критерии в таблице SC требуют дополнительных проверок, включая фактическое время отображения UI, поведение при медленной сети, полную матрицу Windows/DPI/RDP/IME, clean profile с Git 2.43 и работа с реальными участниками usability testing.

Последовательный прогон после первой оптимизации: 39 автоматических тестов прошли, нагрузочный тест выполнен отдельно. Status p95 1678 мс, search model p95 45.80 мс, первая страница 200 commits вместе с lane builder p95 425 мс, diff p95 512 мс. На 20 чистых профилях cold launch p95 331 мс, working set 70.6–70.9 МиБ, private memory 65.1–67.1 МиБ, EXE 11.1 МиБ.

Нативная проверка выполнена на отдельном временном репозитории и профиле: Main показал conflicted и modified paths, unified и aligned side-by-side diff. В окне Resolve выбраны фрагмент Theirs, Save Result сохранил файл при наличии unmerged index stages, Mark Resolved очистил stages и обновил Main. Окно Log показало default Graph/Commit Info/Files/Changes; выбор feature добавил соседнюю линию графа, выбор исторического файла отобразил diff. Через Modules добавлен Output. Через View → Customize toolbar добавлены Merge и разделитель, кнопка перемещена вверх, результат подтверждён в сохранённой конфигурации. Тестовый процесс завершился с кодом 0.

Контрольный release-прогон после повторного использования HEAD из porcelain status: status p95 1775 мс, search model p95 46.52 мс, first graph page p95 425 мс, diff 100 KiB p95 401 мс. Все проверки fixture прошли. Затраты backend и модели укладываются в соответствующие пороги, замеры видимого UI остаются отдельным пунктом. Фиксированные параметры генератора и запись manifest вынесены в `tests/fixtures/performance.rs`.
