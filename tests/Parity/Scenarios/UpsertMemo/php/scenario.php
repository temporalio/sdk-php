<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\UpsertMemo\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UpsertMemoWorkflow
{
    #[WorkflowMethod(name: 'Parity_UpsertMemo')]
    public function run()
    {
        Workflow::upsertMemo(['color' => 'blue']);
        yield Workflow::timer(CarbonInterval::milliseconds(100));

        return 'done';
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(UpsertMemoWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'upsert-memo-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_UpsertMemo',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    $result = $stub->getResult('string');
    if ($result !== 'done') {
        throw new \RuntimeException('unexpected: ' . \var_export($result, true));
    }

    return $workflowId;
}
