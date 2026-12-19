# CodeLore

Компактный нативный Git-клиент для Windows, написанный на Rust.

## Возможности текущей сборки

- Main: открытие, Init и Clone репозитория, список веток, tags и stash, Files с поиском и фильтрами, Changes, Journal, Commit и Output.
- Stage, Unstage и Discard файлов и отдельных текстовых изменений; Commit и Commit & Push; Pull, Fetch, Fetch All и Push.
- Отдельное окно Log с графом истории, выбором веток, сведениями о коммите и историческими файлами и diff.
- Операции с ветками и тегами, Stash, Merge, Rebase, Cherry-Pick, Revert, Reset и управление незавершёнными операциями.
- Окно конфликтов Ours / Result / Theirs с выбором фрагментов, редактированием, Save Result и Mark Resolved.
- Настраиваемый тулбар (View → Customize toolbar), независимые layout Main и Log, светлая и тёмная темы.

Текущий статус проверок и оставшиеся задачи описаны в [списке задач](specs/001-git-desktop-client/tasks.md) и [quickstart.md](specs/001-git-desktop-client/quickstart.md).

## Запуск

Требуется Git for Windows 2.43 или новее. При необходимости выберите другой
`git.exe` через Settings.

Для сборки используйте Rust 1.100.1 и Windows MSVC Build Tools с Windows SDK:

```powershell
cargo build --locked --release
.\target\release\codelore.exe
```

## Проверка

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo bench --locked --bench scenarios
```

Бенчмарк измеряет старт оптимизированной сборки на временных профилях.
Подробные критерии приёмки доступны в [quickstart.md](specs/001-git-desktop-client/quickstart.md).
