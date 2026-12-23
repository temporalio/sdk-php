<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\MalformedOptions;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity\ActivityOptions;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class MalformedOptionsTest extends TestCase
{
    #[Test]
    public function malformedSummaryFailsWorkflowTask(
        #[Stub('Extra_Workflow_MalformedOptions')]
        WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        try {
            $failure = self::waitForWorkflowTaskFailure($client, $stub);

            self::assertSame(
                'sync_worker_receive_frame: SoftJobError: JsonException: Malformed UTF-8 characters, possibly incorrectly encoded',
                \strstr($failure->getMessage(), ' in ', true),
            );
        } finally {
            $stub->terminate('test finished');
        }
    }

    private static function waitForWorkflowTaskFailure(
        WorkflowClientInterface $client,
        WorkflowStubInterface $stub,
    ): Failure {
        $deadline = \microtime(true) + 10;
        do {
            foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
                $failed = $event->getWorkflowTaskFailedEventAttributes();
                if ($failed !== null) {
                    return $failed->getFailure();
                }
            }
            \usleep(100_000);
        } while (\microtime(true) < $deadline);

        self::fail('The Workflow Task did not fail');
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_MalformedOptions')]
    public function handle(): mixed
    {
        return Workflow::executeActivity(
            'any-activity',
            options: ActivityOptions::new()
                ->withStartToCloseTimeout(10)
                ->withSummary(\substr('Заказ', 0, 3)),
        );
    }
}
