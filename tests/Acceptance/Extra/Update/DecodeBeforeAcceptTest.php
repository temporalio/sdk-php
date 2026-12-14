<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Update\DecodeBeforeAccept;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Client\WorkflowUpdateException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class DecodeBeforeAcceptTest extends TestCase
{
    #[Test]
    public function rejectUndecodableArgumentBeforeAccept(
        #[Stub('Extra_Update_DecodeBeforeAccept')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        try {
            $stub->update('add', 'not-an-int');
            $this->fail('Should throw exception');
        } catch (WorkflowUpdateException $e) {
            $failure = $e->getPrevious();
            $this->assertInstanceOf(ApplicationFailure::class, $failure);
            $this->assertSame(InvalidArgumentException::class, $failure->getType());
            $this->assertSame(
                'The passed value of type "string" can not be converted to required type "int"',
                $failure->getOriginalMessage(),
            );
        }

        $this->assertSame(0, $this->countAcceptedUpdates($client, $stub));
    }

    #[Test]
    public function acceptValidUpdateAfterRejectedOne(
        #[Stub('Extra_Update_DecodeBeforeAccept')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        try {
            $stub->update('add', 'not-an-int');
            $this->fail('Should throw exception');
        } catch (WorkflowUpdateException) {
        }

        $this->assertSame(42, $stub->update('add', 42)->getValue(0));

        $stub->signal('exit');
        $this->assertSame(42, $stub->getResult());
        $this->assertSame(1, $this->countAcceptedUpdates($client, $stub));
    }

    private function countAcceptedUpdates(WorkflowClientInterface $client, WorkflowStubInterface $stub): int
    {
        $accepted = 0;
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            if ($event->hasWorkflowExecutionUpdateAcceptedEventAttributes()) {
                ++$accepted;
            }
        }

        return $accepted;
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    private int $sum = 0;
    private bool $exit = false;

    #[WorkflowMethod(name: 'Extra_Update_DecodeBeforeAccept')]
    public function handle()
    {
        yield Workflow::await(fn(): bool => $this->exit);
        return $this->sum;
    }

    #[Workflow\UpdateMethod(name: 'add')]
    public function add(int $value): int
    {
        $this->sum += $value;
        return $this->sum;
    }

    #[Workflow\SignalMethod]
    public function exit(): void
    {
        $this->exit = true;
    }
}
