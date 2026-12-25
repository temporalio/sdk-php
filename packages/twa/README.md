# twa

`twa` (Temporal Workflow Analyzer) finds code that is not deterministic in the workflows of the Temporal PHP SDK.
It reads the source. It does not run PHP.

```bash
cargo install --path packages/twa
twa lint <project>
```

```text
red    App\Lint\DeepCallWorkflow
  workflows/Lint/Tax.php:11  clock  date()
    App\Lint\DeepCallWorkflow::run
      App\Lint\Pricing::total
        App\Lint\Tax::rate
          date()
    The time is different in a replay. Use Workflow::now().

Classes: 1 red, 0 yellow, 0 grey, 0 green. Not checked: 0. Findings: 1. Calls that were not read: 0.
```

| Document | Content |
|---|---|
| [docs/usage.md](docs/usage.md) | The installation, the command, the output and the exit codes |
| [docs/rules.md](docs/rules.md) | Each rule: what it finds, why, and what to do |
| [docs/development.md](docs/development.md) | The layers of the code, the tests and a new rule |
