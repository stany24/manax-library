# Manax library

Manax is a self-hosted server for your comics and manga collection, with a desktop client. This crate is the
contract its programs share: the data types of the API, its error codes and permissions, and a typed client for it.
It is for developers.

> [!NOTE]
> Manax is in beta: the API may still change between releases.

**Looking to run Manax?** Start with the [server](https://git.stan-gouvernon.ch/Stany24/manax-server)'s README.

Manax is split into four repositories:

| Repository | What it is |
| --- | --- |
| [manax-server](https://git.stan-gouvernon.ch/Stany24/manax-server) | The server: an HTTP API on SQLite. Start here. |
| [manax-client](https://git.stan-gouvernon.ch/Stany24/manax-client) | The desktop client for Linux, Windows and macOS. |
| [manax-backup](https://git.stan-gouvernon.ch/Stany24/manax-backup) | An optional backup server the main server copies its data to. |
| [manax-library](https://git.stan-gouvernon.ch/Stany24/manax-library) | The code they share (this repository). |

## What is in it

- **DTOs** (`dto`): the JSON the API sends and takes (camelCase), with the settings, limits and their bounds.
- **Error codes and permissions** (`error_code`, `dto::permission`): their numbers are the wire format and are stored
  by the server, so one is never changed or reused.
- **The API client** (`api`, feature `client`): `ManaxApi`, with token refresh, retries on rate limits and an optional
  response cache for images.
- **The push channel** (`notification`): the events the server sends over its WebSocket.
- **The backup protocol** (`backup`, client side behind feature `backup-client`), between the main server and
  [manax-backup](https://git.stan-gouvernon.ch/Stany24/manax-backup).
- **Shared rules**, so that server and client agree: the password rule and generator, reading modes and double
  pages, volume ranges, where to continue reading, related series.
- **Source plugins** (`dto::source`): the file format of the metadata sources. Plugins are data, never code: the client runs
  them. Those for AniList, MangaDex and MangaUpdates are in [manax-sources](https://git.stan-gouvernon.ch/Stany24/manax-sources).
- **Log files** (`logging`): daily log files, with an anonymized copy that hides titles, paths and addresses,
  except in error messages, written as they are.

## Using it

The crate is not published on crates.io: the other repositories depend on it by path, cloned beside them. The four
repositories are released together under the same version; check out the same release tag (`v0.5.0`, for example) in each.

```toml
[dependencies]
manax-library = { path = "../manax-library" }
```

| Feature | Default | What it adds |
| --- | --- | --- |
| `client` | yes | `ManaxApi`, the HTTP and WebSocket client of the API. |
| `openapi` | no | `utoipa` schemas on the DTOs, for the server's OpenAPI document. |
| `backup-client` | no | The client side of the backup protocol. |

## Writing another client

The server documents its API as OpenAPI: start it with `MANAX_ENVIRONMENT=Development` and read `/openapi/v1.json`,
or browse it at `/scalar`. Live updates come over a WebSocket at `/notificationHub` (see `notification`). The API is
not stable yet: follow the releases.

## Building

You need a recent stable Rust toolchain. `cargo test` runs the tests and `cargo bench` the benchmarks.

## Contributing

Bug reports, ideas and pull requests are welcome on the GitHub mirror of the repository they concern:
[server](https://github.com/stany24/manax-server/issues), [client](https://github.com/stany24/manax-client/issues),
[backup](https://github.com/stany24/manax-backup/issues) or
[library](https://github.com/stany24/manax-library/issues). Pull requests are merged by hand into the main repository,
which the mirror follows.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this project by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
