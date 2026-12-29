<p align="center">
  <img src="assets/flower.svg" width="104" height="104" alt="Логотип lolka-rs">
</p>
<h1 align="center">lolka-rs</h1>
<p align="center">Библиотека для ботов Lolka на Rust · HTTP API v10 · WebSocket Gateway</p>
<p align="center">
  <a href="https://crates.io/crates/lolka"><img src="https://img.shields.io/crates/v/lolka?color=ff967e" alt="crates.io"></a>
  <a href="https://github.com/iamarheys/lolka-rs/actions/workflows/test.yml"><img src="https://github.com/iamarheys/lolka-rs/actions/workflows/test.yml/badge.svg" alt="Rust"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-ffbd98" alt="MIT"></a>
</p>
<p align="center">
  <a href="https://lolka.app/i/nwxRycY3v">Сервер Clippy</a> ·
  <a href="crates/lolka/README.md">Руководство</a> ·
  <a href="crates/lolka/examples/commands.rs">Пример /ping</a> ·
  <a href="https://docs.rs/lolka">API</a> ·
  <a href="crates/lolka-macros/README.md">Макросы</a>
</p>

[Что изменилось в 0.2.0 и как обновиться](docs/SDK-0.2.0.md)

## Подключение через Cargo

```toml
[dependencies]
lolka = "0.2"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## Запуск из исходников

Установите стабильный Rust. Добавьте бота на отдельный тестовый сервер и задайте переменные окружения `LOLKA_TOKEN` и `LOLKA_DEV_GUILD`. Пример синхронизирует команды приложения на этом сервере и может удалить отсутствующие команды.

```sh
cargo run -p lolka --example commands
```

Вызовите `/ping` в Lolka. Бот ответит `pong` только вам.

[Сообщить об ошибке](https://github.com/iamarheys/lolka-rs/issues/new?template=bug.yml) · [Предложить функцию](https://github.com/iamarheys/lolka-rs/issues/new?template=feature.yml) · [Внести изменения](CONTRIBUTING.md)

## Проверки

```sh
cargo test --workspace --all-features
cargo doc --workspace --all-features --no-deps
```

Для тестов токен не нужен. В отчёте об ошибке укажите версию Rust, минимальный пример и ожидаемый результат. Удалите токены и личные данные из журналов.
