# manax-library

Shared contract of server and client.

- [src/dto/](src/dto/): DTOs, camelCase JSON like the C# server. Dates without an offset are read as UTC ([date.rs](src/dto/date.rs)).
- [src/error_code.rs](src/error_code.rs) and [src/dto/permission.rs](src/dto/permission.rs): generated from `ManaxLibrary/ErrorCode.cs` and `ManaxLibrary/DTO/User/Permission.cs`. The numbers are the wire format and stored values: keep them in step.
- [src/api/](src/api/): `ManaxApi` (reqwest) behind the default `client` feature; the server uses `default-features = false`. Single-flight token refresh, short 429 waits, failures as `ApiError`.
