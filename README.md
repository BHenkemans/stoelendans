# Stoelendans

Move a contest team to another laptop, or roll its files back, from a browser. When a team's machine
crashes, staff pick the team, click a free seat on the room map and move it: its latest backup is
restored there and the seat is reassigned.

Stoelendans (Dutch for *musical chairs*) is the web page on top of the `backups` command of
[genix](https://github.com/GEHACK/genix), which pulls `/home/team` off every laptop and takes the
seats and the map from [loom](https://github.com/LuukBlankenstijn/loom).

## Configuration

| Variable | Default | Purpose |
| --- | --- | --- |
| `IP`, `PORT` | `127.0.0.1`, `8080` | Listen address |
| `ACCOUNTS_FILE` | required | One `name:argon2id-hash` per line |
| `BACKUPS_COMMAND` | `backups` | Runs `state`, `history`, `team` and `log` |
| `BACKUPS_ADMIN_COMMAND` | `BACKUPS_COMMAND` | Runs `move`, `rollback`, `now` and `assign`, e.g. `sudo -n backups` |

An account line: `echo "name:$(printf %s 'the password' | argon2 "$(openssl rand -hex 8)" -id -e)"`.
Sessions live in memory, so a restart logs everyone out. Serve it over HTTPS: the session cookie is
`Secure`. The proxy must pass the `Host` header on.

## Development

`dev/backups` stands in for the real command with made-up teams, and `dev/accounts` has the user
`dev` with password `dev`. Install dx at the dioxus version in `Cargo.lock`
(`cargo install dioxus-cli --version 0.7.10 --locked`), then:

```sh
cd crates/app
ACCOUNTS_FILE=$PWD/../../dev/accounts BACKUPS_COMMAND=$PWD/../../dev/backups dx serve
```

Checks:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p stoelendans --no-default-features --features server --locked
cargo clippy -p stoelendans --no-default-features --features server -- -D warnings
cargo check -p stoelendans --target wasm32-unknown-unknown
```

After changing classes, run `dx serve` once and commit the rewritten `crates/app/assets/tailwind.css`.
