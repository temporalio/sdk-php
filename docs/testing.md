# Testing

## Commands

Suites:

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

`tests/bootstrap.php` gets the suite from `--testsuite`, the `--filter` namespace or the file path.
Then it includes `tests/<Suite>/bootstrap.php`. Without a suite, it starts no server.
The Functional and Acceptance suites start the Temporal server and RoadRunner themselves.

## Rules

- End a Unit or Functional test file name with `TestCase.php`.
- End an Arch or Acceptance test file name with `Test.php`.
- PHPUnit does not run a file with another suffix.
- `phpunit.xml.dist` lists the slow Acceptance tests and the time-skipping Functional tests by file.
- Add a new slow test to both lists.
- `phpunit.xml.dist` fails a run on a deprecation.
- Composer applies the patches in `patches/` to PHPUnit.
