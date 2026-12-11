# AGENTS.md

## Always

- Write all English in Simplified Technical English: code, comments, documents, commit messages, pull requests and this file.
- Use short sentences, the active voice and the imperative. Do not use contractions, idioms or semicolons.

## Never

- Do not edit the generated gRPC clients in `src/Client/GRPC`. Change `resources/scripts/generate-client.php` and run `make generate-client`.
- Do not edit `vendor`. Change the `Temporal\Api\*` and `RoadRunner\*` classes in `roadrunner-php/roadrunner-api-dto`.
- Do not start the Temporal server or RoadRunner for the Functional or Acceptance tests.
- Do not run `php-cs-fixer` on `tests`.
- Do not leave `dump()`, `trap()`, `tr()`, `td()` or `var_dump()` in code outside `tests` and `vendor`.

## Project

This repository is the Temporal PHP SDK (`temporal/sdk`, PHP >= 8.2).
The SDK has two parts. The Client part uses `ext-grpc`. The Worker part runs under RoadRunner.
`CONTRIBUTING.md` tells how to set up the environment and sign the CLA.

## Commands

Setup:

```bash
composer install
composer run get:binaries     # downloads ./rr, ./temporal and ./temporal-test-server (see dload.xml)
```

Code generation:

```bash
make generate-client          # regenerates the gRPC clients in src/Client/GRPC
```

`testing/scripts/generate-proto.php` generates only the test service classes in `testing/api`.

## Development

Read @docs/development.md for the architecture and the development rules.

## Testing

Read @docs/testing.md for the test commands and the test rules.

## Quality

Read @docs/quality.md for the code style and static analysis tools.
