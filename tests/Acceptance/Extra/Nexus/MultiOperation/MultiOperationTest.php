<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\MultiOperation;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class MultiOperationTest extends TestCase
{
    #[Test]
    public function requestsAreRoutedByServiceAndOperation(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
        #[Stub('Extra_Nexus_MultiOp_Bootstrap')]
        WorkflowStubInterface $stub,
    ): void {
        $stub->getResult('string');
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__);

        $cases = [
            ['MathService', 'add', [3, 5], 8],
            ['MathService', 'multiply', [4, 7], 28],
            ['EchoService', 'echo', 'hello', 'echo:hello'],
        ];

        foreach ($cases as [$service, $operation, $input, $expected]) {
            [$code, $body] = $http->post($endpoint, $service, $operation, $input);
            self::assertSame(200, $code, "{$service}.{$operation}: {$body}");
            self::assertSame($expected, \json_decode($body, true), "{$service}.{$operation}");
        }
    }
}

#[Service(name: 'MathService')]
interface MathService
{
    #[Operation]
    public function add(array $args): int;

    #[Operation]
    public function multiply(array $args): int;
}

#[ServiceHandler(MathService::class)]
class MathServiceHandler
{
    public function add(array $args): int
    {
        return $args[0] + $args[1];
    }

    public function multiply(array $args): int
    {
        return $args[0] * $args[1];
    }
}

#[Service(name: 'EchoService')]
interface EchoService
{
    #[Operation]
    public function echo(string $value): string;
}

#[ServiceHandler(EchoService::class)]
class EchoServiceHandler
{
    public function echo(string $value): string
    {
        return "echo:{$value}";
    }
}

#[WorkflowInterface]
class MultiOpBootstrapWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_MultiOp_Bootstrap')]
    public function run(): string
    {
        return 'ready';
    }
}
