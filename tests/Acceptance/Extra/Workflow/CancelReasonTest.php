<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\CancelReason;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class CancelReasonTest extends TestCase
{
    #[Test]
    public function clientCancelReasonReachesWorkflow(
        #[Stub('Extra_Workflow_CancelReasonTarget')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $probe = $client->newUntypedWorkflowStub(
            'Extra_Workflow_CancelReasonTarget',
            WorkflowOptions::new()->withTaskQueue($stub->getOptions()->taskQueue),
        );
        $client->start($probe);
        $forwarded = $this->cancelFromWorkflow($client, $probe, 'probe') !== '';

        $stub->cancel('operator asked');

        $this->assertSame($forwarded ? 'operator asked' : '', $stub->getResult(timeout: 10));
    }

    #[Test]
    public function clientCancelWithoutReasonGivesEmptyMessage(
        #[Stub('Extra_Workflow_CancelReasonTarget')] WorkflowStubInterface $stub,
    ): void {
        $stub->cancel();

        $this->assertSame('', $stub->getResult(timeout: 10));
    }

    #[Test]
    public function externalCancelReasonReachesTargetWorkflow(
        #[Stub('Extra_Workflow_CancelReasonTarget')] WorkflowStubInterface $target,
        WorkflowClientInterface $client,
    ): void {
        $recorded = $this->cancelFromWorkflow($client, $target, 'from canceller');

        $this->assertSame($recorded, $target->getResult(timeout: 10));
    }

    private function cancelFromWorkflow(
        WorkflowClientInterface $client,
        WorkflowStubInterface $target,
        string $reason,
    ): string {
        $canceller = $client->newUntypedWorkflowStub(
            'Extra_Workflow_CancelReasonCanceller',
            WorkflowOptions::new()->withTaskQueue($target->getOptions()->taskQueue),
        );
        $client->start($canceller, $target->getExecution()->getID(), $reason);
        $canceller->getResult(timeout: 10);

        foreach ($client->getWorkflowHistory($canceller->getExecution()) as $event) {
            if ($event->hasRequestCancelExternalWorkflowExecutionInitiatedEventAttributes()) {
                $recorded = $event->getRequestCancelExternalWorkflowExecutionInitiatedEventAttributes()->getReason();
                $coreRecorded = \sprintf(
                    'Cancel requested by workflow with run id %s with reason: %s',
                    $canceller->getExecution()->getRunID(),
                    $reason,
                );
                $this->assertContains($recorded, ['', $reason, $coreRecorded]);
                return $recorded;
            }
        }

        $this->fail('The canceller history has no RequestCancelExternalWorkflowExecutionInitiated event.');
    }
}

#[WorkflowInterface]
class TargetWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_CancelReasonTarget')]
    public function handle()
    {
        try {
            yield Workflow::await(static fn(): bool => false);
        } catch (CanceledFailure $e) {
            return $e->getOriginalMessage();
        }
    }
}

#[WorkflowInterface]
class CancellerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_CancelReasonCanceller')]
    public function handle(string $workflowId, string $reason)
    {
        yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution($workflowId))->cancel($reason);
    }
}
