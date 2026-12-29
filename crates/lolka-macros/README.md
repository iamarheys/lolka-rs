# lolka-macros

[Сервер Clippy в Lolka](https://lolka.app/i/nwxRycY3v) · [Переход на 0.2.0](https://github.com/iamarheys/lolka-rs/blob/main/docs/SDK-0.2.0.md)

Макросы команд для [lolka](https://crates.io/crates/lolka). Подключите зависимость `lolka` с флагом `framework` (включён по умолчанию). Импортируйте макрос через `use lolka::command;`. Отдельно добавлять этот пакет не требуется.

```rust,ignore
#[lolka::command(name = "ping", description = "Проверить связь")]
async fn ping(ctx: lolka::CommandContext) -> lolka::Result<()> {
    ctx.ephemeral("pong").await
}
```

Передайте `ping` в `Framework::new().command(ping)`. Макрос генерирует функцию, возвращающую `lolka::Route`. По умолчанию используется путь `::lolka`. При прямом подключении фреймворка укажите `#[command(sdk = "::lolka_framework")]`. Поддерживаются `String`, `bool`, `f32`, `f64`, целые типы Rust до 64 бит, `usize`, `isize`, `UserId`, `RoleId`, `ChannelId`, `AttachmentId`, `Mentionable`, `User`, `Member`, `Role`, `Channel`, `Attachment` и их варианты `Option<T>`. Атрибут `#[description("Текст")]` задаёт описание аргумента.

Лицензия MIT.
