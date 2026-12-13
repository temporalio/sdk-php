<?php

declare(strict_types=1);

use Testo\Application\Config\ApplicationConfig;
use Testo\Application\Config\SuiteConfig;
use Testo\Bridge\Double\DoublePlugin;

\ini_set('error_reporting', '-1');
\ini_set('memory_limit', '-1');

return new ApplicationConfig(
    src: ['src'],
    plugins: [new DoublePlugin()],
    suites: [
        new SuiteConfig(
            name: 'Unit',
            location: ['tests/Unit'],
        ),
    ],
);
