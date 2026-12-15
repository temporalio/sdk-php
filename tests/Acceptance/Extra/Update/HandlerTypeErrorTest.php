<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Update\HandlerTypeError;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class HandlerTypeErrorTest extends TestCase
{
    #[Test]
    public function handlerTypeErrorFailsWorkflowTask(
        #[Stub('Extra_Update_HandlerTypeError')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        self::assertSame(1, $stub->update('fail_once')->getValue(0));

        $failures = [];
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            if ($event->hasWorkflowTaskFailedEventAttributes()) {
                $failures[] = $event->getWorkflowTaskFailedEventAttributes()->getFailure()->getMessage();
            }
        }
        self::assertSame(['strlen(): Argument #1 ($string) must be of type string, array given (type: TypeError, retryable: true)'], $failures);
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    private static int $fails = 0;

    #[WorkflowMethod('Extra_Update_HandlerTypeError')]
    public function run()
    {
        yield Workflow::await(static fn(): bool => false);
    }

    #[Workflow\UpdateMethod('fail_once')]
    public function failOnce(): int
    {
        if (self::$fails === 0) {
            ++self::$fails;
            return \strlen([]);
        }

        return self::$fails;
    }
}
