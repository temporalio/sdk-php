<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\ResultInt\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const EXPECTED = 42;

#[WorkflowInterface]
final class ResultIntWorkflow
{
    #[WorkflowMethod(name: 'Parity_ResultInt')]
    public function run(): int
    {
        return EXPECTED;
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(ResultIntWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'result-int-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_ResultInt',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    $result = $stub->getResult('int');
    if ($result !== EXPECTED) {
        throw new \RuntimeException('unexpected: ' . \var_export($result, true));
    }

    return $workflowId;
}
