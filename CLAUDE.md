# manax-library

Shared contract of server and client.

- [src/dto/](src/dto/): DTOs, camelCase JSON like the C# server. Dates without an offset are read as UTC ([date.rs](src/dto/date.rs)).
- [src/error_code.rs](src/error_code.rs) and [src/dto/permission.rs](src/dto/permission.rs): generated from `ManaxLibrary/ErrorCode.cs` and `ManaxLibrary/DTO/User/Permission.cs`. The numbers are the wire format and stored values: keep them in step.
- [src/api/](src/api/): `ManaxApi` (reqwest) behind the default `client` feature; the server uses `default-features = false`. Single-flight token refresh, short 429 waits, failures as `ApiError`.
- [src/notification.rs](src/notification.rs): push channel contract. Plain WebSocket (not SignalR), one JSON text frame per event: `{"type": "<NotificationType name>", "payload": ...}`. Names and numbers from `ManaxLibrary/Notifications/NotificationType.cs` (copy in [tests/fixtures/](tests/fixtures/)); payloads as C# sends them. Auth at the handshake only (Bearer header, or web access cookie + `X-Manax-Client`); the client reconnects with a fresh token on every drop. `Connected` comes first on every (re)connection: clients resync on it.
