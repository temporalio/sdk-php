<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\CancelDetails;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class CancelDetailsTest extends TestCase
{
    #[Test]
    public function canceledWorkflowDetailsReachClient(
        #[Stub('Extra_Workflow_CancelDetails', args: [true])] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $stub->cancel();

        $details = $this->getCanceledDetails($stub);

        $this->assertSame(2, $details->count());
        $this->assertSame('cleanup finished', $details->getValue(0, 'string'));
        $this->assertSame(123, $details->getValue(1, 'int'));
        $this->assertSame(2, $this->getHistoryDetailsCount($client, $stub));
    }

    #[Test]
    public function rethrownCancellationHasNoDetails(
        #[Stub('Extra_Workflow_CancelDetails', args: [false])] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $stub->cancel();

        $this->assertSame(0, $this->getCanceledDetails($stub)->count());
        $this->assertSame(0, $this->getHistoryDetailsCount($client, $stub));
    }

    #[Test]
    public function workflowCancelsItselfWithDetailsWithoutCancelRequest(
        #[Stub('Extra_Workflow_CancelDetailsWithoutRequest')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $details = $this->getCanceledDetails($stub);

        $this->assertSame(1, $details->count());
        $this->assertSame('canceled by itself', $details->getValue(0, 'string'));
        $this->assertSame(1, $this->getHistoryDetailsCount($client, $stub));
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            $this->assertFalse($event->hasWorkflowExecutionCancelRequestedEventAttributes());
        }
    }

    private function getCanceledDetails(WorkflowStubInterface $stub): ValuesInterface
    {
        try {
            $stub->getResult(timeout: 10);
        } catch (WorkflowFailedException $e) {
            $failure = $e->getPrevious();
            $this->assertInstanceOf(CanceledFailure::class, $failure);
            return $failure->getDetails();
        }

        $this->fail('The workflow did not complete as canceled.');
    }

    private function getHistoryDetailsCount(WorkflowClientInterface $client, WorkflowStubInterface $stub): int
    {
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            if ($event->hasWorkflowExecutionCanceledEventAttributes()) {
                $details = $event->getWorkflowExecutionCanceledEventAttributes()->getDetails();
                return $details === null ? 0 : $details->getPayloads()->count();
            }
        }

        $this->fail('The workflow history has no WorkflowExecutionCanceled event.');
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_CancelDetails')]
    public function handle(bool $withDetails)
    {
        try {
            yield Workflow::await(static fn(): bool => false);
        } catch (CanceledFailure $e) {
            if ($withDetails) {
                throw new CanceledFailure(
                    'cleanup finished',
                    EncodedValues::fromValues(['cleanup finished', 123]),
                );
            }

            throw $e;
        }
    }
}

#[WorkflowInterface]
class WithoutRequestWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_CancelDetailsWithoutRequest')]
    public function handle()
    {
        yield Workflow::timer(1);

        throw new CanceledFailure('canceled by itself', EncodedValues::fromValues(['canceled by itself']));
    }
}
