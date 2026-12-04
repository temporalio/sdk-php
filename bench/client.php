<?php

declare(strict_types=1);

require __DIR__ . '/../vendor/autoload.php';

use Temporal\Client\GRPC\ServiceClient;
use Temporal\Client\WorkflowClient;
use Temporal\Client\WorkflowOptions;

$client = WorkflowClient::create(ServiceClient::create('127.0.0.1:7477'));

$scenarios = [
    'timers_par' => [10, 1000],
    'timers_seq' => [10, 100],
    'scopes' => [10, 500],
    'scopes_cancel' => [10, 500],
    'side_effects' => [10, 500],
    'versions' => [10, 500],
    'uuid' => [10, 500],
    'signals' => [10, 200],
    'updates' => [10, 100],
    'queries' => [10, 200],
    'children' => [10, 20],
    'await_timeout' => [10, 100],
    'memo' => [10, 200],
    'continue_as_new' => [10, 20],
    'mutex' => [10, 200],
    'local_await' => [10, 1000],
];
$selected = \array_slice($argv, 1) ?: \array_keys($scenarios);

foreach ($selected as $name) {
    [$instances, $ops] = $scenarios[$name];
    $start = \hrtime(true);
    $stubs = [];
    for ($i = 0; $i < $instances; $i++) {
        $stub = $client->newUntypedWorkflowStub($name, WorkflowOptions::new()->withTaskQueue('bench'));
        if ($name === 'updates' || $name === 'queries') {
            $client->start($stub);
        } else {
            $client->start($stub, $ops);
        }
        $stubs[] = $stub;
    }
    foreach ($stubs as $stub) {
        if ($name === 'signals') {
            for ($j = 0; $j < $ops; $j++) {
                $stub->signal('add', 1);
            }
        }
        if ($name === 'updates') {
            for ($j = 0; $j < $ops; $j++) {
                $stub->update('add', 1);
            }
            $stub->signal('exit');
        }
        if ($name === 'queries') {
            for ($j = 0; $j < $ops; $j++) {
                $stub->query('get');
            }
            $stub->signal('exit');
        }
    }
    $results = [];
    foreach ($stubs as $stub) {
        $results[] = $stub->getResult(timeout: 300);
    }
    $end = \hrtime(true);
    echo \json_encode([
        'scenario' => $name,
        'instances' => $instances,
        'ops' => $ops,
        'start' => $start,
        'end' => $end,
        'wall_ms' => \round(($end - $start) / 1e6),
        'result0' => $results[0],
    ]), "\n";
}
