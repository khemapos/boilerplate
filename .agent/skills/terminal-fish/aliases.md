# Fish Shell Aliases

Source: `~/.config/fish/conf.d/zzz_aliases.fish`

## Navigation

| Alias | Expansion | Purpose |
|---|---|---|
| `dk` | `cd ~/Desktop` | Desktop |
| `dg` | `cd ~/Documents/Github` | GitHub repos |
| `dev` | `cd ~/Development` | Development folder |
| `doc` | `cd ~/Documents` | Documents |
| `dd` | `cd ~/Downloads` | Downloads |

## Git

| Alias | Expansion | Purpose |
|---|---|---|
| `add` | `git add .` | Stage all changes |
| `commit "msg"` | `git commit -m "msg"` | Commit with message |
| `push <branch>` | `git push origin <branch>` | Push to remote |
| `pull <branch>` | `git pull origin <branch>` | Pull from remote |
| `ship "msg"` | `git add -A && commit && push origin main` | Stage + commit + push (one-liner) |
| `glog` | `git log --oneline --graph` | Visual git log |
| `gd` | `git diff` | Show diff |
| `gs` | `git status` | Short status |

### `ship` Pattern

The `ship` command is the standard deploy shortcut:
```fish
ship "feat: add invoice module"
# Equivalent to:
# git add -A
# git commit -m "feat: add invoice module"
# git push origin main
```

## Network & System

| Alias | Action | Purpose |
|---|---|---|
| `ip` | Show local IP addresses (excludes 127.0.0.1) | Get LAN IP |
| `kk` | Kill processes on all dev ports | Clean restart |
| `ports` | Show listening ports | Debug port conflicts |

### `kk` — Kill Dev Ports

Kills all processes on development ports in one command:
```
Ports killed: 8080-8082, 50050-50054, 5173-5174, 3000-3002, 9090-9092
```

Use after a crash or when switching between projects.

## Rust / Cargo

| Alias | Expansion | Purpose |
|---|---|---|
| `cw` | `cargo watch -x run --no-restart` | Hot-reload dev server (clean Ctrl+C) |
| `cr` | `cargo run` | Run project |
| `cc` | `cargo check` | Type check |
| `ct` | `cargo test` | Run tests (accepts extra args) |
| `cb` | `cargo build` | Build (accepts extra args) |

### `cw` — Cargo Watch

The `--no-restart` flag ensures:
- Current process finishes cleanly before rebuilding
- No orphaned processes on Ctrl+C
- gRPC server shuts down gracefully (ShutdownCoordinator runs)

```fish
cw                          # Start with hot reload
# Saves a file → recompiles → restarts
# Ctrl+C → clean shutdown
```

## Docker

| Alias | Expansion | Purpose |
|---|---|---|
| `logs <container>` | `docker logs --tail 50 -f <container>` | Tail container logs |

## When to Use Which

| Scenario | Command |
|---|---|
| Start coding | `dg` → `cd anachak_rust` → `cw` |
| Quick check after edit | `cc` |
| Run tests | `ct` |
| Deploy to main | `ship "fix: resolve auth bug"` |
| Ports stuck | `kk` then `cw` |
| Check what's running | `ports` |
| Debug gRPC | `list` then `show ServiceName` |
