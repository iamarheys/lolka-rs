# lolka-macros

[Сервер Clippy в Lolka](https://lolka.app/i/nwxRycY3v) · Вопросы по коду и обсуждение библиотеки.

Макросы команд для [lolka](https://crates.io/crates/lolka). Подключите зависимость `lolka` с флагом `framework` (включён по умолчанию). Импортируйте макрос через `use lolka::command;`. Отдельно добавлять этот пакет не требуется.

```rust,ignore
#[lolka::command(name = "ping", description = "Проверить связь")]
async fn ping(ctx: lolka::CommandContext) -> lolka::Result<()> {
    ctx.ephemeral("pong").await
}
```

Передайте `ping` в `Framework::new().command(ping)`. Макрос генерирует функцию, возвращающую `lolka::Route`. Имя зависимости в проекте должно быть `lolka`. Поддерживаются аргументы String, i64, bool, f64 и их обёртки Option. Атрибут `#[description("Текст")]` задаёт описание аргумента.

Лицензия MIT.
