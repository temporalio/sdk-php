<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Idempotency;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowOptions;
use Temporal\Nexus\Attribute\AsyncOperation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\WorkflowHandle;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoint;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class RequestIdIdempotencyTest extends TestCase
{
    #[Test]
    public function operationTokenDependsOnlyOnNexusRequestId(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-idempotent');
        $requestIdA = 'idempotency-test-A-' . \bin2hex(\random_bytes(4));
        $requestIdB = 'idempotency-test-B-' . \bin2hex(\random_bytes(4));

        $tokenA = self::startOperation($http, $endpoint, $requestIdA, 'payload-1');
        $tokenRetry = self::startOperation($http, $endpoint, $requestIdA, 'payload-2');
        $tokenB = self::startOperation($http, $endpoint, $requestIdB, 'payload-1');

        self::assertSame($tokenA, $tokenRetry);
        self::assertNotSame($tokenA, $tokenB);
    }

    private static function startOperation(
        NexusHttpClient $http,
        NexusEndpoint $endpoint,
        string $requestId,
        string $input,
    ): string {
        [$code, $body, ] = $http->post(
            $endpoint,
            'IdempotentWorkflowService',
            'longRun',
            $input,
            [
                'Nexus-Callback-Url' => 'http://callback.example.local/done',
                'Nexus-Request-Id' => $requestId,
            ],
        );
        self::assertSame(201, $code, $body);

        $token = \json_decode($body, true)['token'];
        self::assertIsString($token, $body);
        return $token;
    }
}

#[Service(name: 'IdempotentWorkflowService')]
class IdempotentWorkflowService
{
    #[AsyncOperation(resultType: 'string')]
    public function longRun(string $input): WorkflowHandle
    {
        return WorkflowHandle::fromWorkflowMethod(
            IdempotentHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class IdempotentHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Idempotency_Handler')]
    public function handle(string $input)
    {
        yield Workflow::timer(CarbonInterval::seconds(3));
        return 'done:' . $input;
    }
}
