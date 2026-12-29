# lolka-rs

[![Rust](https://github.com/iamarheys/lolka-rs/actions/workflows/test.yml/badge.svg)](https://github.com/iamarheys/lolka-rs/actions/workflows/test.yml)

**Rust SDK для ботов Lolka** · Bot API v10 · WebSocket Gateway · MIT

[Сервер Clippy в Lolka](https://lolka.app/i/nwxRycY3v) · [Руководство](crates/lolka/README.md) · [Пример /ping](crates/lolka/examples/commands.rs) · [Макросы](crates/lolka-macros/README.md)

## Запуск из исходников

Установите стабильный Rust. Добавьте бота на отдельный тестовый сервер и задайте переменные окружения `LOLKA_TOKEN` и `LOLKA_DEV_GUILD`. Пример синхронизирует команды приложения на этом сервере и может удалить отсутствующие команды.

```sh
cargo run -p lolka --example commands
```

Вызовите `/ping` в Lolka. Бот ответит `pong` только вам.

## Подключение через Cargo

```toml
[dependencies]
lolka = "0.1.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

[Сообщить об ошибке](https://github.com/iamarheys/lolka-rs/issues/new?template=bug.yml) · [Предложить функцию](https://github.com/iamarheys/lolka-rs/issues/new?template=feature.yml) · [Внести изменения](CONTRIBUTING.md)

## Проверки

```sh
cargo test --workspace --all-features
cargo doc --workspace --all-features --no-deps
```

Для тестов токен не нужен. В отчёте об ошибке укажите версию Rust, минимальный пример и ожидаемый результат. Удалите токены и личные данные из журналов.
