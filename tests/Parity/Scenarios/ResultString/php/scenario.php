<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\ResultString\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const EXPECTED = 'Hello, Temporal!';

#[WorkflowInterface]
final class ResultStringWorkflow
{
    #[WorkflowMethod(name: 'Parity_ResultString')]
    public function run(): string
    {
        return EXPECTED;
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(ResultStringWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'result-string-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_ResultString',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    $result = $stub->getResult('string');
    if ($result !== EXPECTED) {
        throw new \RuntimeException('unexpected: ' . \var_export($result, true));
    }

    return $workflowId;
}
