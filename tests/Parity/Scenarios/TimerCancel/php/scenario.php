<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\TimerCancel\Php;

use Carbon\CarbonInterval;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Worker\WorkerInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimerCancelWorkflow
{
    #[WorkflowMethod(name: 'Parity_TimerCancel')]
    public function run()
    {
        $longTimer = Workflow::async(static function () {
            yield Workflow::timer(CarbonInterval::seconds(10));
        });
        yield Workflow::timer(CarbonInterval::seconds(1));
        $longTimer->cancel();

        try {
            yield $longTimer;
        } catch (CanceledFailure) {
            return 'canceled';
        }

        return 'fired';
    }
}

function parity_php_register(WorkerInterface $worker): void
{
    $worker->registerWorkflowTypes(TimerCancelWorkflow::class);
}

function parity_php_run(WorkflowClientInterface $client, string $taskQueue): string
{
    $workflowId = 'timer-cancel-php-' . \bin2hex(\random_bytes(6));

    $stub = $client->newUntypedWorkflowStub(
        'Parity_TimerCancel',
        WorkflowOptions::new()
            ->withWorkflowId($workflowId)
            ->withTaskQueue($taskQueue)
            ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
    );

    $client->start($stub);
    $result = $stub->getResult('string');
    if ($result !== 'canceled') {
        throw new \RuntimeException('unexpected: ' . \var_export($result, true));
    }

    return $workflowId;
}
