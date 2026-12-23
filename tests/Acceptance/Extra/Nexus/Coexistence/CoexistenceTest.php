<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Coexistence;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class CoexistenceTest extends TestCase
{
    #[Test]
    public function workerServesWorkflowActivityAndNexusOperation(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
        #[Stub('Extra_Nexus_Coexistence_Wf')]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame('activity-result:hello', $stub->getResult('string'));

        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'test-nexus-coexist');

        [$code, $resp, ] = $http->post($endpoint, 'CoexistService', 'ping', 'pong');
        self::assertSame(200, $code, $resp);
        self::assertSame('pong-pong', \json_decode($resp));
    }
}

#[ActivityInterface(prefix: 'Extra_Nexus_Coexistence_')]
class CoexistenceActivity
{
    #[ActivityMethod]
    public function process(string $input): string
    {
        return "activity-result:{$input}";
    }
}

#[WorkflowInterface]
class CoexistenceWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Coexistence_Wf')]
    public function run(): string
    {
        $activity = Workflow::newActivityStub(
            CoexistenceActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(10),
        );
        return $activity->process('hello');
    }
}

#[Service(name: 'CoexistService')]
interface CoexistService
{
    #[Operation]
    public function ping(string $word): string;
}

#[ServiceHandler(CoexistService::class)]
class CoexistServiceHandler
{
    public function ping(string $word): string
    {
        return "pong-{$word}";
    }
}
