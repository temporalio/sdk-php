<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Activity;

use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ActivityCanceledException;
use Temporal\Exception\Client\ActivityHeartbeatException;
use Temporal\Interceptor\Header;
use Temporal\Internal\Activity\ActivityContext;
use Temporal\Worker\Transport\RPCConnectionInterface;
use Temporal\Workflow\WorkflowExecution;

final class ActivityContextTestCase extends TestCase
{
    public function testHeartbeatErrorKeepsReason(): void
    {
        $exception = $this->catchHeartbeatException(['canceled' => true, 'error' => 'activity not found']);

        self::assertSame(ActivityHeartbeatException::class, $exception::class);
        self::assertSame('activity not found', $exception->getPrevious()?->getMessage());
    }

    public function testCancelRequestIsNotHeartbeatError(): void
    {
        $exception = $this->catchHeartbeatException(['canceled' => true, 'error' => '']);

        self::assertSame(ActivityCanceledException::class, $exception::class);
    }

    private function catchHeartbeatException(array $response): ActivityCanceledException
    {
        $rpc = $this->createMock(RPCConnectionInterface::class);
        $rpc->method('call')->willReturn($response);
        $context = new ActivityContext($rpc, DataConverter::createDefault(), EncodedValues::empty(), Header::empty());
        $context->getInfo()->type->name = 'Probe';
        $context->getInfo()->workflowExecution = new WorkflowExecution('workflow-id', 'run-id');

        try {
            $context->heartbeat(null);
        } catch (ActivityCanceledException $e) {
            return $e;
        }

        self::fail('Expected an ActivityCanceledException');
    }
}
