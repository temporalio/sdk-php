# Feature parity

The tool compares Temporal SDKs with the server API spec (`temporalio/api`).
It reports the RPCs, fields and enum values that an SDK does not use.

## Usage

```bash
composer install
bin/feature-parity report --api=../../../temporal-api php=../.. go=../../../sdk-go java=../../../sdk-java
bin/feature-parity backtest --api=../../../temporal-api php=../.. go=../../../sdk-go java=../../../sdk-java
vendor/bin/phpunit
```

`buf` must be in `PATH`.

## Pipeline

1. `Spec` reads the proto image with `buf` and builds the spec items: `Rpc`, `Field`, `EnumValue`.
   An item is worker-only when only worker RPCs (`Poll*`, `RespondWorkflowTask*`) reach it.
2. `Source` indexes the hand-written code of each SDK into identifier tokens per function.
3. `Analysis\Matcher` gives each item a status for one SDK: covered, weak, missing or engine.
   `Language` translates an item into the names of the language.
4. `Parity\GapFinder` finds the gaps of one SDK: items that another SDK uses, and missing members of a message or an enum that the SDK uses.
5. `Report` writes markdown.

`Backtest` removes a commit that closed a gap and makes sure that the gap comes back.

## Extension

- A new language: implement `Language\Language` and add the SDK to `config/sdks.php`.
- A new SDK checkout layout: change its entry in `config/sdks.php`.
- A new proto spec (Cloud API, RoadRunner protocol, coresdk): add a `Spec\ProtoSource`.
- A new backtest case: add a `BacktestCase` to `config/backtest-cases.php`.

## Limits

The matcher compares identifiers, not types.
Worker-side features of engine SDKs (PHP through RoadRunner, Python and TypeScript through sdk-core) do not use the proto names in the SDK code.
For these features, use the `temporalio/features` harness.
