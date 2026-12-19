![Falala](mark.svg)

# Falala

**Unofficial, independent project.** This fork is based on T3 Code. It is not affiliated with, endorsed by, or maintained by T3 Tools, Inc. The upstream MIT copyright and permission notice are preserved in [LICENSE](LICENSE).

Falala is an experimental Rust and GPUI desktop reader for local agent conversations. The desktop branch contains a new native application. It does not ship the upstream clients, services, icons, or logos.

## Try it on macOS

Use a current Rust toolchain and Xcode Command Line Tools. The app needs an existing compatible local SQLite workspace. It opens the database read-only and never starts agents. No Python process or network service is required at runtime.

```sh
cargo test --locked
cargo run --locked -- --check
cargo run --locked
```

Set `FALALA_DB` to an absolute database path to override the default `~/.t3/userdata/statev2.sqlite`. The check prints only counts. Do not publish your database or transcripts.

Select a conversation in the left column to read its latest 60 messages. Use **Show active** to focus on requests, running work and failures. The list covers unarchived threads. A background worker checks for database changes once a second.

This is an early read-only prototype. It depends on an internal schema that may change. Sending messages, resolving requests, managing agents and rendering attachments are outside this build.
