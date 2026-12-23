<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Activity\ActivityMethod;

use Temporal\Activity;
use Temporal\Activity\ActivityMethod;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class ActivityMethodTest extends TestCase
{
    public function testMethodWithAttribute(
        #[Stub('Extra_Activity_ActivityMethod', args: ['method' => 'withAttribute'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(1, $stub->getResult('int'));
    }

    public function testMethodWithoutAttributeIsNotRegistered(
        #[Stub('Extra_Activity_ActivityMethod', args: ['method' => 'withoutAttribute'])]
        WorkflowStubInterface $stub,
    ): void {
        $this->expectException(WorkflowFailedException::class);
        $stub->getResult('int');
    }

    public function testMagicMethodIsIgnored(
        #[Stub('Extra_Activity_ActivityMethod', args: ['method' => '__invoke'])]
        WorkflowStubInterface $stub,
    ): void {
        $this->expectException(WorkflowFailedException::class);
        $stub->getResult(type: 'int');
    }
}


#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod(name: "Extra_Activity_ActivityMethod")]
    public function handle(string $method)
    {
        $activityStub = Workflow::newActivityStub(
            TestActivity::class,
            Activity\ActivityOptions::new()->withScheduleToCloseTimeout(10),
        );
        return yield $activityStub->{$method}();
    }
}

#[Activity\ActivityInterface(prefix: 'Extra_Activity_ActivityMethod.')]
class TestActivity
{
    #[ActivityMethod]
    public function withAttribute()
    {
        return 1;
    }

    public function withoutAttribute()
    {
        return 2;
    }

    public function __invoke()
    {
        return 3;
    }
}
