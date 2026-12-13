<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\ResultObject\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const EXPECTED = [
    'active' => true,
    'count' => 3,
    'name' => 'temporal',
    'ratio' => 0.5,
    'tags' => ['a', 'b'],
];

#[WorkflowInterface]
final class ResultObjectWorkflow
{
    #[WorkflowMethod(name: 'Parity_ResultObject')]
    public function run(): array
    {
        return EXPECTED;
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(ResultObjectWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'result-object-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_ResultObject',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    $result = $stub->getResult('array');
    if ($result !== EXPECTED) {
        throw new \RuntimeException('unexpected: ' . \var_export($result, true));
    }

    return $workflowId;
}
