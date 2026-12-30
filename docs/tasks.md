# Built-in Tasks

remotex ships with built-in tasks you can run through the web UI (Tasks → Run a task). Each task maps to a command that depends on the target's transport — SSH (Linux/Unix) or WinRM (Windows).

## Available tasks

| Task | SSH (Linux) command | WinRM (Windows) command | Purpose |
|---|---|---|---|
| `ping` | `uptime; hostname` | `Get-Date; $env:COMPUTERNAME` | Verify connectivity and basic identity |
| `disk` | `df -h` | `Get-Volume` (usage %) | Check disk usage |
| `osinfo` | `uname -a; /etc/os-release` | `Get-ComputerInfo` | Gather OS and system information |

## Running a built-in task

### Via the web UI

1. Start the server: `REMOTEX_MASTER_KEY=... cargo run -- server`
2. Open `http://127.0.0.1:3000/`
3. Go to **Tasks → Run a task**
4. Choose a task (`ping`, `disk`, or `osinfo`)
5. Select hosts or an inventory group
6. Run — results appear per-host with exit status, stdout, stderr

### Via the CLI

Built-in tasks are just commands, so you can run them with `remotex exec`:

```bash
# Ping all Linux hosts
remotex exec --inventory inventory/hosts.yaml --group linux \
  --command "uptime; hostname"

# Disk usage on a Windows host
remotex exec --host win01 --user Administrator --transport winrm \
  --password '...' --command "Get-Volume"

# OS info on one Linux host
remotex exec --host linux01 --user root --key-file ~/.ssh/id_ed25519 \
  --command "uname -a; /etc/os-release"
```

## Custom tasks (scripts)

Through the web UI you can upload scripts to the `scripts` directory and run them as custom tasks. The server stores uploaded scripts under `--scripts-dir` (default `scripts`).

## Adding a new built-in task

Built-in tasks live in the server handlers. To add one:

1. Add a new row to the task table in `src/server/handlers/tasks.rs`
2. Map the task name to an SSH command and a WinRM command
3. Restart the server

## Task results

Each task run produces a per-host `HostResult`:

| Field | Meaning |
|---|---|
| `host` | Target hostname |
| `transport` | `ssh` or `winrm` |
| `success` | Whether the command exited successfully |
| `exit_status` | Exit code (if available) |
| `stdout` | Standard output |
| `stderr` | Standard error |
| `error` | Error message, if the run failed |

Results are aggregated into a `RunResult` with `ok` and `failed` counts.

## Next steps

- [Web Server & UI](server-ui.md) — run tasks through the browser
- [CLI Reference](cli-reference.md) — `remotex exec` for ad-hoc commands
- [Examples](examples.md) — complete task scenarios
