<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\ChildStartFailure;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class ChildStartFailureTest extends TestCase
{
    #[Test]
    public function getExecutionRejectsWithAlreadyStartedFailure(
        #[Stub('Extra_Workflow_ChildStartFailure', args: ['execution'], executionTimeout: '10 seconds')]
        WorkflowStubInterface $stub,
    ): void {
        $this->assertAlreadyStartedFailure($stub);
    }

    #[Test]
    public function signalRejectsWithAlreadyStartedFailure(
        #[Stub('Extra_Workflow_ChildStartFailure', args: ['signal'], executionTimeout: '10 seconds')]
        WorkflowStubInterface $stub,
    ): void {
        $this->assertAlreadyStartedFailure($stub);
    }

    private function assertAlreadyStartedFailure(WorkflowStubInterface $stub): void
    {
        try {
            $stub->getResult();
            self::fail('The workflow did not fail');
        } catch (WorkflowFailedException $e) {
            $failure = $e->getPrevious();
            self::assertInstanceOf(ApplicationFailure::class, $failure);
            self::assertSame('ChildWorkflowExecutionAlreadyStartedError', $failure->getType());
            self::assertSame('child workflow execution already started', $failure->getOriginalMessage());
            self::assertFalse($failure->isNonRetryable());
            self::assertTrue($failure->getDetails()->isEmpty());
            self::assertNull($failure->getPrevious());
        }
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod('Extra_Workflow_ChildStartFailure')]
    public function handle(string $call)
    {
        $type = 'Extra_Workflow_ChildStartFailure_Child';
        $options = ChildWorkflowOptions::new()
            ->withWorkflowId(Workflow::getInfo()->execution->getID() . '-child');

        yield Workflow::newUntypedChildWorkflowStub($type, $options)->start();

        $duplicate = Workflow::newUntypedChildWorkflowStub($type, $options);
        $duplicate->start();

        yield match ($call) {
            'execution' => $duplicate->getExecution(),
            'signal' => $duplicate->signal('ping'),
        };
    }
}

#[WorkflowInterface]
class ChildWorkflow
{
    #[WorkflowMethod('Extra_Workflow_ChildStartFailure_Child')]
    public function handle()
    {
        yield Workflow::await(static fn(): bool => false);
    }
}
