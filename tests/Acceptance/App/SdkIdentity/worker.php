<?php

declare(strict_types=1);

use Composer\InstalledVersions;
use Temporal\Common\SdkVersion;
use Temporal\WorkerFactory;

$vendorDir = \dirname(__DIR__, 4) . '/vendor';
$loader = require $vendorDir . '/autoload.php';
$loader->unregister();
\spl_autoload_register([$loader, 'loadClass']);

$installed = require $vendorDir . '/composer/installed.php';
$installed['versions'][SdkVersion::PACKAGE_NAME]['version'] = $argv[1];
InstalledVersions::reload($installed);

$factory = WorkerFactory::create();
$factory->newWorker('sdk-identity');
$factory->run();
