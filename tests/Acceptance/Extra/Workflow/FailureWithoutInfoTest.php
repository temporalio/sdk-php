<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\FailureWithoutInfo;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class FailureWithoutInfoTest extends TestCase
{
    #[Test]
    public function clientGetsTheFailureMessage(
        #[Stub('Extra_Workflow_FailureWithoutInfo_Failing')] WorkflowStubInterface $stub,
    ): void {
        try {
            $stub->getResult(timeout: 10);
            self::fail('The workflow must fail.');
        } catch (WorkflowFailedException $e) {
            $failure = $e->getPrevious();
            self::assertInstanceOf(ApplicationFailure::class, $failure);
            self::assertSame('failure message', $failure->getOriginalMessage());
            self::assertSame('UnknownFailure: failure message', $failure->getMessage());
        }
    }

    #[Test]
    public function parentWorkflowGetsTheFailureMessage(
        #[Stub('Extra_Workflow_FailureWithoutInfo_Parent')] WorkflowStubInterface $stub,
    ): void {
        $result = $stub->getResult('array', timeout: 10);

        self::assertSame('failure message', $result['originalMessage']);
        self::assertSame('UnknownFailure: failure message', $result['message']);
    }
}

#[WorkflowInterface]
class FailingWorkflow
{
    #[WorkflowMethod('Extra_Workflow_FailureWithoutInfo_Failing')]
    public function handle(): void
    {
        $failure = new TemporalFailure('exception message');
        $failure->setFailure((new Failure())->setMessage('failure message'));

        throw $failure;
    }
}

#[WorkflowInterface]
class ParentWorkflow
{
    #[WorkflowMethod('Extra_Workflow_FailureWithoutInfo_Parent')]
    public function handle(): array
    {
        try {
            Workflow::newUntypedChildWorkflowStub('Extra_Workflow_FailureWithoutInfo_Failing')->execute();
        } catch (ChildWorkflowFailure $e) {
            $failure = $e->getPrevious();

            return [
                'originalMessage' => $failure->getOriginalMessage(),
                'message' => $failure->getMessage(),
            ];
        }
    }
}
