# AGENTS.md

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

Tests:

```bash
composer run test:unit            # tests/Unit (*TestCase.php)
composer run test:func            # tests/Functional, uses the Java time-skipping test server
composer run test:func-timeskip   # the time-skipping subset of tests/Functional
composer run test:arch            # tests/Arch
composer run test:accept          # tests/Acceptance, uses the Temporal dev server
composer run test:accept-fast     # Acceptance without the slow tests
composer run test:accept-slow     # only the slow Acceptance tests
```

One test:

```bash
vendor/bin/phpunit --testsuite=Unit --filter=MyTestCase
vendor/bin/phpunit tests/Acceptance/Harness/Activity/BasicTest.php
```

`tests/bootstrap.php` finds the suite from `--testsuite`, from the namespace in `--filter`, or from the file path.
Then it includes `tests/<Suite>/bootstrap.php`. If it cannot find the suite, it does not start a server.
The Functional and Acceptance suites start the Temporal server and RoadRunner themselves. Do not start them manually.

Quality:

```bash
composer run cs:diff          # dry run
composer run cs:fix
composer run psalm
composer run psalm:baseline
```

`php-cs-fixer` and Psalm include only `src` and `testing/src`. Do not run `php-cs-fixer` on `tests`.

Code generation:

```bash
make generate-client          # regenerates the gRPC clients in src/Client/GRPC
```

Change `resources/scripts/generate-client.php`, not the generated clients.
The Temporal API classes come from the `roadrunner/api-dto` package.
`testing/scripts/generate-proto.php` generates only the test service classes in `testing/api`.

## Development

Read @docs/development.md for the architecture and the development rules.

## Tests

- Unit and Functional test files must end with `TestCase.php`. Arch and Acceptance test files must end with `Test.php`. PHPUnit does not run a file with another suffix.
- `phpunit.xml.dist` lists the slow Acceptance tests and the time-skipping Functional tests by file. Add a new slow test to both lists.
- `phpunit.xml.dist` fails a run on a deprecation.
- Composer applies the patches in `patches/` to PHPUnit.

## English style: ASD-STE100 (STE)

- Write all English in Simplified Technical English: code, comments, documents, commit messages, pull requests and this file.
- Use short sentences, the active voice and the imperative. Do not use contractions, idioms or semicolons.
