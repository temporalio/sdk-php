<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\WorkflowCancel\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WorkflowCancelWorkflow
{
    #[WorkflowMethod(name: 'Parity_WorkflowCancel')]
    public function run()
    {
        yield Workflow::await(static fn(): bool => false);

        return 'completed';
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(WorkflowCancelWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'workflow-cancel-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_WorkflowCancel',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    \usleep(200_000);
    $stub->cancel();

    try {
        $stub->getResult('string');
    } catch (WorkflowFailedException $e) {
        if ($e->getPrevious() instanceof CanceledFailure) {
            return $workflowId;
        }
        throw $e;
    }

    throw new \RuntimeException('expected the workflow to be canceled');
}
