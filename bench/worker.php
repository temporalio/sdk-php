<?php

declare(strict_types=1);

require __DIR__ . '/../vendor/autoload.php';
require __DIR__ . '/workflows.php';

$factory = \Temporal\WorkerFactory::create();
$worker = $factory->newWorker('bench');
$worker->registerWorkflowTypes(...\Bench\WORKFLOWS);
$factory->run();
