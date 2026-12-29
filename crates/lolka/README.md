# lolka

[Сервер Clippy в Lolka](https://lolka.app/i/nwxRycY3v) · Вопросы по коду и обсуждение библиотеки.

Неофициальная библиотека Rust для ботов в [Lolka](https://lolka.app). Поддерживает HTTP Bot API v10, события через WebSocket Gateway и слэш-команды. Для проверки токена достаточно HTTP-клиента. Для интерактивного бота начните с команды `/ping`.

## Установка

В новом проекте выполните

```sh
cargo add lolka
cargo add tokio --features macros,rt-multi-thread
```

Задайте переменную окружения `LOLKA_TOKEN` с токеном **бота** без префикса `Bot `. Примеры читают окружение процесса. Файл `.env` сам по себе не загружается. Не помещайте токен в исходники и отчёты об ошибках.

## Первая команда

Вставьте пример в `src/main.rs`. Задайте `LOLKA_DEV_GUILD` с числовым ID своего тестового сервера, на который уже добавлен бот. Запустите `cargo run` и вызовите `/ping` в Lolka. Ответ увидит только автор команды.

**Важно.** `auto_sync` синхронизирует весь набор команд приложения в выбранной области. Отсутствующие в коде команды могут быть удалены. Для первого запуска используйте отдельное тестовое приложение и сервер. Без `auto_sync` фреймворк обрабатывает уже зарегистрированные команды.

```no_run
use lolka::{command, Client, CommandContext, Framework, Id, Result};

#[command(description = "Проверить связь с ботом")]
async fn ping(ctx: CommandContext) -> Result<()> {
    ctx.ephemeral("pong").await
}

#[tokio::main]
async fn main() -> Result<()> {
    let token = std::env::var("LOLKA_TOKEN").expect("Задайте LOLKA_TOKEN");
    let guild: u64 = std::env::var("LOLKA_DEV_GUILD")
        .expect("Задайте LOLKA_DEV_GUILD")
        .parse().expect("ID сервера должен быть числом");
    let routes = Framework::new().command(ping).auto_sync(Some(Id::new(guild)));
    Client::builder(token).framework(routes).build()?.run().await
}
```

## Аргументы и ответы

Макрос `#[command]` превращает асинхронную функцию в фабрику маршрута. Первым параметром идёт `CommandContext`. Затем можно объявить `String`, `i64`, `bool` и `f64`. Необязательные аргументы оберните в `Option<T>` и поставьте после обязательных.

```rust
use lolka::{command, CommandContext, Framework, Result};

#[command(description = "Показать номер задачи")]
async fn issue(ctx: CommandContext,
    #[description("Номер задачи")] number: i64,
    private: Option<bool>,
) -> Result<()> {
    let text = format!("Задача №{number}");
    if private.unwrap_or(true) {
        ctx.ephemeral(text).await
    } else {
        ctx.reply(text).await
    }
}
let routes = Framework::new().command(issue);
```

Для долгой операции сначала вызовите `ctx.defer().await?`, затем `ctx.edit_response("Готово").await?`. Такой ответ публичный. Для отложенного приватного ответа используйте `ctx.interaction.defer(ctx.context.rest(), true).await?`.

## HTTP без Gateway

Для утилиты, которая только вызывает API, достаточно `lolka = { version = "0.1.1", default-features = false, features = ["rest"] }`. Этот пример проверяет подключение без отправки сообщений.

```no_run
#[tokio::main]
async fn main() -> lolka::Result<()> {
    let token = std::env::var("LOLKA_TOKEN").expect("Задайте LOLKA_TOKEN");
    let rest = lolka::Rest::builder(token).build()?;
    let bot = rest.current_user().await?;
    println!("Бот подключён, ID {}", bot.id);
    Ok(())
}
```

## Выбор возможностей

| Флаг Cargo | Что подключает |
| --- | --- |
| Без флагов и с `default-features = false` | Модели, идентификаторы, события и права |
| `rest` | HTTP-клиент, постраничное чтение и обработку ограничений запросов |
| `cache` | Локальный кеш состояния |
| `gateway` | WebSocket, обработчики событий, `rest` и `cache` |
| `framework` | Команды, макросы и `gateway` |
| `test-utils` | Локальные тестовые серверы и `testing::MockClient` |

По умолчанию включены `gateway` и `framework`. Для обработки обычных сообщений реализуйте `EventHandler::message_create`. Запрашивайте `Intents::GUILD_MESSAGES` и `Intents::MESSAGE_CONTENT`, если обработчику нужен текст. Отбрасывайте сообщения ботов, чтобы избежать циклических ответов.

## Если что-то не работает

- **Бот не подключается.** Проверьте переменную окружения в том терминале, где запускается процесс. При HTTP 401 проверьте токен, при 403 проверьте права бота в канале.
- **Команда не появилась.** Сверьте ID тестового сервера и область регистрации. Убедитесь, что приложение подключилось к Gateway.
- **Команда срабатывает дважды.** Проверьте, не запущена ли вторая копия обработчика с тем же токеном.

Лицензия MIT. Полный текст находится в файле LICENSE.
