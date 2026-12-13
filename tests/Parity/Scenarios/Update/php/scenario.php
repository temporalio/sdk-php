<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\Update\Php;

use Carbon\CarbonInterval;
use Temporal\Client\Update\LifecycleStage;
use Temporal\Client\Update\UpdateOptions;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Client\WorkflowUpdateException;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const TARGET = 3;

#[WorkflowInterface]
final class UpdateWorkflow
{
    private int $total = 0;

    #[WorkflowMethod(name: 'Parity_Update')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->total >= TARGET);

        return $this->total;
    }

    #[UpdateMethod(name: 'add')]
    public function add(int $value): int
    {
        $this->total += $value;

        return $this->total;
    }

    #[UpdateValidatorMethod(forUpdate: 'add')]
    public function validateAdd(int $value): void
    {
        if ($value <= 0) {
            throw new \InvalidArgumentException('value must be positive');
        }
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(UpdateWorkflow::class);
}

function apply_update(WorkflowStubInterface $stub, string $updateId, int $value): int
{
    return $stub->startUpdate(
        UpdateOptions::new('add', LifecycleStage::StageCompleted)
            ->withUpdateId($updateId)
            ->withResultType('int'),
        $value,
    )->getResult();
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'update-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_Update',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    \usleep(200_000);

    try {
        apply_update($stub, 'add-rejected', -1);
        throw new \RuntimeException('expected the validator to reject the update');
    } catch (WorkflowUpdateException) {
    }

    $first = apply_update($stub, 'add-1', 1);
    $second = apply_update($stub, 'add-2', 2);
    $result = $stub->getResult('int');
    if ([$first, $second, $result] !== [1, 3, TARGET]) {
        throw new \RuntimeException('unexpected: ' . \var_export([$first, $second, $result], true));
    }

    return $workflowId;
}
