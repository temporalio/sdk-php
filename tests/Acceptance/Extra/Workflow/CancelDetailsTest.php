<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\CancelDetails;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity;
use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowOptions;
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

    #[Test]
    public function canceledActivityDetailsReachWorkflow(
        #[Stub('Extra_Workflow_CancelDetailsActivityParent')] WorkflowStubInterface $stub,
    ): void {
        $this->assertSame(
            [ActivityFailure::class, CanceledFailure::class, 'activity cleanup', 7],
            $stub->getResult('array', timeout: 30),
        );
    }

    #[Test]
    public function canceledChildDetailsReachParent(
        #[Stub('Extra_Workflow_CancelDetailsChildParent')] WorkflowStubInterface $stub,
    ): void {
        $this->assertSame(
            [ChildWorkflowFailure::class, CanceledFailure::class, 'cleanup finished', 123],
            $stub->getResult('array', timeout: 30),
        );
    }

    #[Test]
    public function activityCancelWithoutRequestFails(
        #[Stub('Extra_Workflow_CancelDetailsUnexpectedActivityCancel')] WorkflowStubInterface $stub,
    ): void {
        $this->assertSame(
            [
                ActivityFailure::class,
                ApplicationFailure::class,
                'unexpected activity cancel error: not requested',
                CanceledFailure::class,
                'not requested',
            ],
            $stub->getResult('array', timeout: 30),
        );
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

#[WorkflowInterface]
class ActivityParentWorkflow
{
    private ?array $result = null;

    #[WorkflowMethod(name: 'Extra_Workflow_CancelDetailsActivityParent')]
    public function handle()
    {
        $activity = Workflow::newActivityStub(
            CancelableActivity::class,
            ActivityOptions::new()
                ->withScheduleToCloseTimeout('1 minute')
                ->withHeartbeatTimeout('2 seconds')
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1))
                ->withCancellationType(ActivityCancellationType::WaitCancellationCompleted),
        );

        $scope = Workflow::async(function () use ($activity) {
            try {
                yield $activity->cancelWithDetails();
            } catch (ActivityFailure $e) {
                $this->result = describeCanceledFailure($e);
            }
        });
        yield Workflow::timer(1);
        $scope->cancel();

        yield Workflow::await(fn(): bool => $this->result !== null);

        return $this->result;
    }
}

#[ActivityInterface]
class CancelableActivity
{
    #[ActivityMethod('Extra_Workflow_CancelDetails_cancelWithDetails')]
    public function cancelWithDetails(): void
    {
        try {
            while (true) {
                \usleep(100_000);
                Activity::heartbeat('waiting');
            }
        } catch (ActivityCanceledException) {
            throw new CanceledFailure('activity cleanup', EncodedValues::fromValues(['activity cleanup', 7]));
        }
    }

    #[ActivityMethod('Extra_Workflow_CancelDetails_cancelWithoutRequest')]
    public function cancelWithoutRequest(): void
    {
        throw new CanceledFailure('not requested', EncodedValues::fromValues(['not requested']));
    }
}

#[WorkflowInterface]
class UnexpectedActivityCancelWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_CancelDetailsUnexpectedActivityCancel')]
    public function handle()
    {
        $activity = Workflow::newActivityStub(
            CancelableActivity::class,
            ActivityOptions::new()
                ->withScheduleToCloseTimeout('1 minute')
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        );

        try {
            yield $activity->cancelWithoutRequest();
        } catch (ActivityFailure $e) {
            $application = $e->getPrevious();
            $canceled = $application->getPrevious();
            return [
                $e::class,
                $application::class,
                $application->getOriginalMessage(),
                $canceled::class,
                $canceled->getDetails()->getValue(0, 'string'),
            ];
        }
    }
}

#[WorkflowInterface]
class ChildParentWorkflow
{
    private ?array $result = null;

    #[WorkflowMethod(name: 'Extra_Workflow_CancelDetailsChildParent')]
    public function handle()
    {
        $child = Workflow::newUntypedChildWorkflowStub(
            'Extra_Workflow_CancelDetails',
            ChildWorkflowOptions::new()
                ->withChildWorkflowCancellationType(ChildWorkflowCancellationType::WaitCancellationCompleted),
        );

        $scope = Workflow::async(function () use ($child) {
            try {
                yield $child->execute([true]);
            } catch (ChildWorkflowFailure $e) {
                $this->result = describeCanceledFailure($e);
            }
        });
        yield Workflow::timer(1);
        $scope->cancel();

        yield Workflow::await(fn(): bool => $this->result !== null);

        return $this->result;
    }
}

function describeCanceledFailure(\Throwable $e): array
{
    $canceled = $e->getPrevious();

    return [
        $e::class,
        $canceled::class,
        $canceled->getDetails()->getValue(0, 'string'),
        $canceled->getDetails()->getValue(1, 'int'),
    ];
}
