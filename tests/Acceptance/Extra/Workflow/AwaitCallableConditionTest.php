<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\AwaitCallableCondition;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class AwaitCallableConditionTest extends TestCase
{
    #[Test]
    public function arrayCallable(
        #[Stub('Extra_Workflow_AwaitCallableCondition', args: ['array'])]
        WorkflowStubInterface $stub,
    ): void {
        $stub->signal('ready');

        $this->assertTrue($stub->getResult());
    }

    #[Test]
    public function stringCallable(
        #[Stub('Extra_Workflow_AwaitCallableCondition', args: ['string'])]
        WorkflowStubInterface $stub,
    ): void {
        $this->assertTrue($stub->getResult());
    }

    #[Test]
    public function invokableObject(
        #[Stub('Extra_Workflow_AwaitCallableCondition', args: ['object'])]
        WorkflowStubInterface $stub,
    ): void {
        $stub->signal('ready');

        $this->assertTrue($stub->getResult());
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    private bool $ready = false;

    #[WorkflowMethod(name: 'Extra_Workflow_AwaitCallableCondition')]
    public function handle(string $form): \Generator
    {
        $condition = match ($form) {
            'array' => [$this, 'isReady'],
            'string' => __NAMESPACE__ . '\\alwaysReady',
            'object' => $this,
        };

        yield Workflow::await($condition);

        return true;
    }

    public function isReady(): bool
    {
        return $this->ready;
    }

    public function __invoke(): bool
    {
        return $this->ready;
    }

    #[SignalMethod]
    public function ready(): void
    {
        $this->ready = true;
    }
}

function alwaysReady(): bool
{
    return true;
}
