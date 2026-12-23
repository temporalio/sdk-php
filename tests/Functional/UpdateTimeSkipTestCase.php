<?php

declare(strict_types=1);

namespace Temporal\Tests\Functional;

use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Testing\TimeSkippingWorkflowTestCase;

final class UpdateTimeSkipTestCase extends TimeSkippingWorkflowTestCase
{
    private WorkflowStubInterface $stub;

    protected function setUp(): void
    {
        parent::setUp();
        $client = $this->workflowClient->withTimeout(10);
        $this->stub = $client->newUntypedWorkflowStub(
            'Update.greet',
            WorkflowOptions::new()->withTaskQueue('default'),
        );
        $client->start($this->stub);
    }

    public function testUpdateHandleResultSkipsTimer(): void
    {
        $result = $this->stub->startUpdate('addNameAfterTimer', 'Test', 1800)->getResult(10);

        self::assertSame('Hello, Test!', $result);
    }

    public function testCompletedUpdateSkipsTimer(): void
    {
        $result = $this->stub->update('addNameAfterTimer', 'Test', 1800)->getValue(0);

        self::assertSame('Hello, Test!', $result);
    }

    public function testWorkflowStaysOpenAfterUpdateHandleResult(): void
    {
        $this->stub->startUpdate('addNameAfterTimer', 'Test', 1800)->getResult(10);
        $this->stub->signal('exit');

        self::assertSame(['Hello, Test!'], $this->stub->getResult('array', 10));
    }

    public function testWorkflowStaysOpenAfterCompletedUpdate(): void
    {
        $this->stub->update('addNameAfterTimer', 'Test', 1800);
        $this->stub->signal('exit');

        self::assertSame(['Hello, Test!'], $this->stub->getResult('array', 10));
    }

    public function testNextUpdateSkipsItsTimer(): void
    {
        $this->stub->update('addNameAfterTimer', 'First', 1800);

        $result = $this->stub->update('addNameAfterTimer', 'Second', 1800)->getValue(0);

        self::assertSame('Hello, Second!', $result);
    }
}
