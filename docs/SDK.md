# SDK для Lolka Bot API v10

[Официальная документация](https://lolka.app/developers/bots) · [Пример бота](../crates/lolka/examples/commands.rs) · [Сервер Clippy в Lolka](https://lolka.app/i/nwxRycY3v)

## Выбор функций

По умолчанию доступны Gateway и команды. Для клиента HTTP в соседнем крейте достаточно такой зависимости.

```toml
lolka = { version = "0.2", default-features = false, features = ["rest"] }
```

| Функция | Что подключает |
| --- | --- |
| Без функций | Модели, идентификаторы, события и права |
| `rest` | HTTP, пагинацию и ответы на взаимодействия |
| `cache` | Кеш без подключения к сети |
| `gateway` | REST, кеш, WebSocket и обработчики |
| `framework` | Gateway, маршрутизацию и макросы |
| `test-utils` | Gateway и локальные HTTP/WS-серверы для тестов |

## Команды

```rust
use lolka::prelude::*;
use std::time::Duration;

#[command(name = "echo", description = "Повторить сообщение")]
async fn echo(
    ctx: CommandContext,
    #[description("Текст сообщения")] text: String,
    private: Option<bool>,
) -> Result<()> {
    if private.unwrap_or(true) {
        ctx.ephemeral(text).await
    } else {
        ctx.reply(text).await
    }
}

fn router() -> Framework {
    Framework::new()
        .route(echo().cooldown(Scope::User, Duration::from_secs(5)))
        .on_error(|ctx, err| async move {
            eprintln!("Ошибка команды {err}");
            ctx.ephemeral("Не удалось выполнить команду").await
        })
}
```

Макрос создаёт фабрику `Route`. Поддерживаются `String`, `bool`, `f32`, `f64`, целые типы Rust до 64 бит, `usize`, `isize`, `UserId`, `RoleId`, `ChannelId`, `AttachmentId`, `Mentionable`, `User`, `Member`, `Role`, `Channel`, `Attachment` и их варианты `Option<T>`. Обязательные аргументы ставьте первыми. Для ручных определений и захвата состояния используйте `Route::new`, как в Clippy.

- `Framework::command(echo)` добавляет команду. Для `/tools echo` используйте `.subcommand("tools", "Инструменты", echo())`.
- `.middleware(...)` выполняет асинхронную проверку до команды. Ошибки проверок и вызова получает `.on_error(...)`. Если ответ уже отправлен, для дополнительного сообщения используйте `followup`.
- `Route::permissions` проверяет серверные права по кешу. При отсутствии данных доступ закрыт. Паузы действуют на пользователя, сервер или канал в пределах одного экземпляра маршрута.
- Для долгой работы сначала вызовите `ctx.defer().await?`, затем `ctx.edit_response("Готово").await?`.

Передайте роутер в `Client::builder(token).framework(router())`. Это устанавливает обработчик клиента. Для совместной работы с кнопками и другими событиями вызывайте `router.dispatch(CommandContext::new(ctx, interaction))` из собственного обработчика, как в Clippy.

**Синхронизация может удалить команды, которых нет в роутере.** По умолчанию она выключена. Вызов `.auto_sync(Some(guild_id))` сверяет определения при READY на одном сервере, `.auto_sync(None)` делает это глобально. При совпадении определений PUT пропускается. Для проверки без сети вызовите `router.definitions()?`.

## Обработка событий

```rust
use lolka::{DispatchMode, DispatchOptions, Overflow};
use std::time::Duration;

let options = DispatchOptions {
    capacity: 2048,
    mode: DispatchMode::PerGuild { limit: 8 },
    overflow: Overflow::Stop,
    handler_timeout: Some(Duration::from_secs(15)),
    shutdown_timeout: Duration::from_secs(5),
};
```

Передайте настройки через `ClientBuilder::dispatch`. По умолчанию очередь вмещает 1024 события, обработка последовательная, таймаута на обработчик нет. В режиме `Concurrent` обработчики сообщений и взаимодействий могут завершаться в произвольном порядке. В `PerGuild` порядок внутри сервера сохраняется, личные сообщения идут в общей очереди. События изменения кеша дожидаются завершения активных вызовов.

При переполнении `Stop` останавливает Gateway с ошибкой. `DropNewest` пропускает новое событие и продолжает работу, поэтому кеш может устареть. `Client::metrics()` возвращает общие счётчики переполнений, таймаутов, переподключений и максимум заполнения. Таймаут отменяет future обработчика, но отдельные задачи `tokio::spawn` продолжают работу. Для блокирующих операций используйте `spawn_blocking`.

## REST и кеш

- `RestBuilder::max_in_flight(16)` ограничивает одновременные запросы всех клонов. `Rest::metrics()` возвращает число попыток и число повторов.
- `RetryPolicy::IdempotentOnly` допускает повтор POST при невозможности установить соединение. После неоднозначной серверной ошибки повтор разрешён только идемпотентным методам. `Always` может продублировать сообщение. `Never` отключает повторы транспортных и серверных ошибок. Для 429 действует отдельный `max_rate_limit_retries`.
- `ApiError` предоставляет `is_not_found()`, `is_forbidden()` и `is_rate_limited()`.
- `message_pages`, `member_pages`, `reaction_pages` и `guild_pages` возвращают потоки страниц. Используйте `futures_util::pin_mut!` и `TryStreamExt::try_next`. При остановке чтения следующая страница не запрашивается.
- `Cache::with_limits(CacheLimits { max_guilds: Some(500), ttl: None })` ограничивает число серверов. TTL отсчитывается от READY или создания/обновления сервера и проверяется при чтении. При удалении снимка пропадают и его каналы. Лимиты по умолчанию выключены. Для ботов с проверками прав учитывайте, что данные могут отсутствовать до следующего обновления.

## Проверка без токена

[Тест роутера](../crates/lolka/tests/framework.rs) показывает `MockClient` и сценарии ответов. Для низкоуровневых тестов доступны `MockHttpServer` и `WsServer`. Серверы слушают только loopback.

```powershell
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-features --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```
