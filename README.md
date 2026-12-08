# dockex

Docker & Podman compose orchestration across server fleets. Lightweight native CLI, `@sinkaroid/dockex` standardizes container redeployments with pre-flight stack inspection, automated resource pruning, resilient Linux kernel page-cache flushing, and clean log detachment.

---

## The Problems

Managing Compose redeployments across mixed server fleets, CI runners, and developer machines often devolves into brittle ad-hoc shell scripts chaining `compose down`, `system prune`, `pull`, `up -d`, and `logs -f`. Over time, dangling image layers, unused volumes, and unfreed Linux kernel page caches accumulate on memory-constrained VPS hosts—leading to slow pulls or memory pressure during restarts.

At the same time, naive one-liners that hardcode `echo 3 | sudo tee /proc/sys/vm/drop_caches` break deployments inside unprivileged containers (`/.dockerenv`, `/run/.containerenv`, read-only `/proc/sys`), rootless Podman setups, or non-Linux workstations. Mixed Docker and Podman hosts also force operators to remember engine-specific flags, while `Ctrl+C` during log tailing in wrapper scripts can unexpectedly abort the wrapper before clean detachment.

## The Solutions

dockex runs the entire redeployment workflow into a lightweight, zero-runtime native Rust binary, delivering a deterministic 7-step lifecycle with minimal startup overhead and predictable cross-environment behavior.

### Core Design

- **Pre-Flight Compose Inspection**: Scans `compose.yaml`, `compose.yml`, `docker-compose.yaml`, or `docker-compose.yml` upfront, prints a service-and-image Stack Overview, and resolves the runtime via `CLI Flag > x-engine > Interactive Prompt / ~/.dockex.json` across both **Docker** and **Podman**.
- **Resilient Memory Flushing**: Runs `sync` and drops Linux kernel page caches (`/proc/sys/vm/drop_caches`) before and after `compose pull` when permitted, while gracefully skipping with a non-fatal notice on non-Linux hosts, containers, unprivileged environments, or when `--skip-flush` / `flushMemory: false` is configured.
- **Clean Log Detachment**: Masks parent `SIGINT` / Windows console `Ctrl+C` while streaming `<engine> compose logs -f`, allowing operators to detach cleanly without stopping background containers.

## Capability

- **Minimal Native Binary**: Compiled to a standalone native binary (<300 KB) with no runtime interpreter overhead.
- **Docker & Podman Support**: First-class support for both engines, with automatic detection via the top-level `x-engine` Compose attribute.
- **Stack Overview**: Prints detected services, target images, and local builds before starting redeployment.
- **7-Step Lifecycle**: Automates `compose down`, `system prune`, kernel page-cache flushing, `compose pull`, `compose up -d`, and log streaming.
- **Resilient Memory Flushing**: Drops kernel page caches (`/proc/sys/vm/drop_caches`) on Linux when permitted, and skips gracefully on non-Linux hosts, containers, or unprivileged environments without failing deployments.

## Installation

```bash
npm install -g @sinkaroid/dockex@latest
dockex
```

### Declarative Engine (`x-engine`)

Declare your target container engine at the root of `compose.yaml`, `compose.yml`, `docker-compose.yaml`, or `docker-compose.yml`:

```yaml
x-engine: podman # or "docker"

services:
  web:
    image: ghcr.io/org/web:latest
  api:
    build: .
```

When set, `dockex` skips the interactive engine prompt and prints a stack summary:

```text
📦 Stack Overview (2 services detected):
  • web → ghcr.io/org/web:latest
  • api → [local build]

📌 Engine auto-detected via 'x-engine: podman' in compose file.
```

Engine resolution order:

1. CLI flag (`--engine`, `--docker`, `--podman`)
2. Compose top-level `x-engine` attribute
3. Interactive prompt (defaulting to stored config or `docker`)

### CLI Commands & Flags

| Command                         | Description                                       |
| :------------------------------ | :------------------------------------------------ |
| `dockex`                        | Run the full 7-step redeploy workflow             |
| `dockex redeploy`               | Explicit alias for the redeploy workflow          |
| `dockex deploy`                 | Explicit alias for the redeploy workflow          |
| `dockex --engine <engine>`      | Specify runtime engine (`docker` or `podman`)     |
| `dockex --docker`               | Shorthand for `--engine docker`                   |
| `dockex --podman`               | Shorthand for `--engine podman`                   |
| `dockex --skip-flush`, `-s`     | Skip kernel memory cache flushing (Steps 3 and 5) |
| `dockex config set <key> <val>` | Store a setting persistently in `~/.dockex.json`  |
| `dockex config get <key>`       | Read a stored setting                             |
| `dockex --help`                 | Show usage information                            |

### The 7-Step Deployment Flow

1. **Compose Down** — `<engine> compose down` stops and removes active containers.
2. **System Prune** — `<engine> system prune -a --volumes -f` removes unused containers, images, volumes, and networks.
3. **Pre-Pull Memory Flush** — Runs `sync` and writes `3` to `/proc/sys/vm/drop_caches` on Linux when permitted.
4. **Compose Pull** — `<engine> compose pull` fetches updated remote images.
5. **Post-Pull Memory Flush** — Secondary kernel page-cache flush before starting containers.
6. **Compose Up** — `<engine> compose up -d` starts services in detached mode.
7. **Log Streaming** — Streams `<engine> compose logs -f`. Pressing `Ctrl+C` detaches cleanly without stopping running containers.

## Configuration

Settings are persisted in `.dockex.json` inside your user home directory (`$HOME/.dockex.json` on Linux/macOS, `%USERPROFILE%\.dockex.json` on Windows), with read fallback to legacy `.shipx.json` and `.dockerized.json`:

```bash
# Set default container engine to Podman
dockex config set engine podman

# Disable memory cache flush globally
dockex config set flushMemory false

# Inspect current configuration
dockex config get engine
```

## Legal

This tool can be freely copied, modified, altered, distributed without any attribution whatsoever. However, if you feel
like this tool deserves an attribution, mention it. It won't hurt anybody.

> Licence: WTF.
