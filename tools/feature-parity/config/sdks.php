<?php

declare(strict_types=1);

use Temporal\FeatureParity\Language\Go;
use Temporal\FeatureParity\Language\Java;
use Temporal\FeatureParity\Language\Php;
use Temporal\FeatureParity\Language\Python;
use Temporal\FeatureParity\Language\TypeScript;
use Temporal\FeatureParity\Source\Sdk;

return [
    'php' => static fn(string $dir): Sdk => new Sdk(
        'php',
        $dir,
        new Php(),
        ['src'],
        ['#^src/Client/GRPC/(ServiceClient|OperatorClient|CloudClient)(Interface)?\.php$#'],
        true,
    ),
    'go' => static fn(string $dir): Sdk => new Sdk(
        'go',
        $dir,
        new Go(),
        ['.'],
        ['#_test\.go$#', '#^(mocks|test|contrib|internal/cmd)/#'],
        false,
    ),
    'java' => static fn(string $dir): Sdk => new Sdk(
        'java',
        $dir,
        new Java(),
        ['temporal-sdk/src/main', 'temporal-serviceclient/src/main/java', 'temporal-testing/src/main'],
        [],
        false,
    ),
    'python' => static fn(string $dir): Sdk => new Sdk(
        'python',
        $dir,
        new Python(),
        ['temporalio'],
        [
            '#^temporalio/(api|contrib)/#',
            '#^temporalio/bridge/(proto|sdk-core)/#',
            '#^temporalio/bridge/services_generated\.py$#',
        ],
        true,
    ),
    'typescript' => static fn(string $dir): Sdk => new Sdk(
        'typescript',
        $dir,
        new TypeScript(),
        ['packages'],
        [
            '#/(node_modules|lib)/#',
            '#^packages/(proto|core-bridge/sdk-core|test|test-helpers|docs|create-project|nyc-test-coverage)/#',
            '#\.d\.ts$#',
        ],
        true,
    ),
];
