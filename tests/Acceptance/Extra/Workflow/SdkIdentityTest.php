<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\SdkIdentity;

use PHPUnit\Framework\Attributes\Test;
use Symfony\Component\Process\Process;
use Temporal\Api\Sdk\V1\EnhancedStackTrace;
use Temporal\Api\Worker\V1\WorkerHeartbeat;
use Temporal\Api\Worker\V1\WorkerInfo;
use Temporal\Api\Worker\V1\WorkerListInfo;
use Temporal\Api\Workflowservice\V1\DescribeWorkerRequest;
use Temporal\Api\Workflowservice\V1\ListWorkersRequest;
use Temporal\Api\Workflowservice\V1\ListWorkersResponse;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\SdkVersion;
use Temporal\Testing\SystemInfo;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Runtime\Feature;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class SdkIdentityTest extends TestCase
{
    private const PHP_SDK_NAME = 'temporal-php-2';
    private const ROADRUNNER_BASELINE_SDK_VERSION = '2.5.0';
    private const HEARTBEAT_WAIT_SECONDS = 15;
    private const REQUESTS_WAIT_SECONDS = 15;

    #[Test]
    public function everyWorkflowRunReportsPhpSdk(
        #[Stub('Extra_Workflow_SdkIdentity')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        $firstRun = $stub->getExecution();
        $stub->getResult();
        $continuedRun = $stub->getExecution();
        $childRun = self::childExecution($client, $firstRun);

        self::assertNotSame($firstRun->getRunID(), $continuedRun->getRunID());
        foreach ([$firstRun, $childRun, $continuedRun] as $execution) {
            self::assertHistoryReportsPhpSdk($client, $execution);
        }
    }

    #[Test]
    public function everyWorkerHeartbeatReportsPhpSdk(
        WorkflowClientInterface $client,
        State $runtime,
        Feature $feature,
    ): void {
        $response = self::waitWorkerHeartbeats($client, $runtime->namespace, $feature->taskQueue);

        self::assertNotSame(0, $response->getWorkersInfo()->count());

        /** @var WorkerInfo $info */
        foreach ($response->getWorkersInfo() as $info) {
            self::assertHeartbeatReportsPhpSdk($info->getWorkerHeartbeat());
        }

        /** @var WorkerListInfo $worker */
        foreach ($response->getWorkers() as $worker) {
            self::assertSame(self::PHP_SDK_NAME, $worker->getSdkName());
            self::assertSame(self::expectedWorkerSdkVersion(), $worker->getSdkVersion());

            $described = $client->getServiceClient()->DescribeWorker(
                (new DescribeWorkerRequest())
                    ->setNamespace($runtime->namespace)
                    ->setWorkerInstanceKey($worker->getWorkerInstanceKey()),
            );
            self::assertHeartbeatReportsPhpSdk($described->getWorkerInfo()->getWorkerHeartbeat());
        }
    }

    #[Test]
    public function enhancedStackTraceReportsPhpSdk(
        #[Stub('Extra_Workflow_SdkIdentityBlocked')] WorkflowStubInterface $stub,
    ): void {
        try {
            $trace = $stub->query('__enhanced_stack_trace')?->getValue(0, EnhancedStackTrace::class);

            self::assertInstanceOf(EnhancedStackTrace::class, $trace);
            self::assertSame(self::PHP_SDK_NAME, $trace->getSdk()->getName());
            self::assertSame(SdkVersion::getSdkVersion(), $trace->getSdk()->getVersion());
        } finally {
            $stub->signal('exit');
        }
    }

    #[Test]
    public function everyRoadRunnerRequestSendsPhpSdkHeaders(State $runtime): void
    {
        $fixtures = $runtime->workDir . '/tests/Acceptance/App/SdkIdentity';
        $server = new Process([PHP_BINARY, $fixtures . '/grpc-server.php']);
        $server->start();
        $server->waitUntil(static fn(): bool => \str_contains($server->getOutput(), "\n"));
        $port = (int) $server->getOutput();
        $roadRunner = new Process(
            command: [
                SystemInfo::detect()->rrExecutable,
                'serve',
                '-w',
                $runtime->rrConfigDir,
                '-o',
                'rpc.listen=tcp://127.0.0.1:0',
                '-o',
                "temporal.address=127.0.0.1:$port",
                '-o',
                'server.command=' . \implode(',', [PHP_BINARY, $fixtures . '/worker.php', '9.8.7.0']),
            ],
            cwd: $runtime->workDir,
        );
        $roadRunner->start();

        try {
            foreach (self::waitRoadRunnerRequests($server, $roadRunner) as $request) {
                self::assertSame([self::PHP_SDK_NAME], $request['metadata']['client-name'], $request['method']);
                self::assertSame(['9.8.7'], $request['metadata']['client-version'], $request['method']);
            }
        } finally {
            $roadRunner->stop();
            $server->stop();
        }
    }

    private static function expectedWorkerSdkVersion(): string
    {
        $version = SdkVersion::getSdkVersion();

        return $version === '' ? self::ROADRUNNER_BASELINE_SDK_VERSION : $version;
    }

    private static function assertHistoryReportsPhpSdk(
        WorkflowClientInterface $client,
        WorkflowExecution $execution,
    ): void {
        $metadata = [];
        foreach ($client->getWorkflowHistory($execution) as $event) {
            if ($event->hasWorkflowTaskCompletedEventAttributes()) {
                $metadata[] = $event->getWorkflowTaskCompletedEventAttributes()->getSdkMetadata();
            }
        }

        self::assertNotSame([], $metadata, 'The workflow history has no WorkflowTaskCompleted event.');
        self::assertSame(self::PHP_SDK_NAME, $metadata[0]->getSdkName());
        self::assertSame(self::expectedWorkerSdkVersion(), $metadata[0]->getSdkVersion());
        foreach ($metadata as $item) {
            self::assertContains($item->getSdkName(), ['', self::PHP_SDK_NAME]);
            self::assertContains($item->getSdkVersion(), ['', self::expectedWorkerSdkVersion()]);
        }
    }

    private static function assertHeartbeatReportsPhpSdk(WorkerHeartbeat $heartbeat): void
    {
        self::assertSame(self::PHP_SDK_NAME, $heartbeat->getSdkName());
        self::assertSame(self::expectedWorkerSdkVersion(), $heartbeat->getSdkVersion());
    }

    private static function childExecution(
        WorkflowClientInterface $client,
        WorkflowExecution $parent,
    ): WorkflowExecution {
        foreach ($client->getWorkflowHistory($parent) as $event) {
            if ($event->hasChildWorkflowExecutionStartedEventAttributes()) {
                $child = $event->getChildWorkflowExecutionStartedEventAttributes()->getWorkflowExecution();
                return new WorkflowExecution($child->getWorkflowId(), $child->getRunId());
            }
        }

        self::fail('The workflow history has no ChildWorkflowExecutionStarted event.');
    }

    /**
     * @return list<array{method: non-empty-string, metadata: array<non-empty-string, list<string>>}>
     */
    private static function waitRoadRunnerRequests(Process $server, Process $roadRunner): array
    {
        $deadline = \microtime(true) + self::REQUESTS_WAIT_SECONDS;
        do {
            $output = $server->getOutput();
            if (\str_contains($output, '"PollWorkflowTaskQueue"') && \str_contains($output, '"PollActivityTaskQueue"') && \str_ends_with($output, "\n")) {
                return \array_map(
                    static fn(string $line): array => \json_decode($line, true, flags: JSON_THROW_ON_ERROR),
                    \array_slice(\explode("\n", \trim($output)), 1),
                );
            }
            \usleep(50_000);
        } while ($roadRunner->isRunning() && \microtime(true) < $deadline);

        self::fail("RoadRunner does not poll the server.\n" . $roadRunner->getErrorOutput() . $server->getErrorOutput());
    }

    private static function waitWorkerHeartbeats(
        WorkflowClientInterface $client,
        string $namespace,
        string $taskQueue,
    ): ListWorkersResponse {
        $request = (new ListWorkersRequest())->setNamespace($namespace);

        $deadline = \microtime(true) + self::HEARTBEAT_WAIT_SECONDS;
        do {
            $response = $client->getServiceClient()->ListWorkers($request);
            /** @var WorkerListInfo $worker */
            foreach ($response->getWorkers() as $worker) {
                if ($worker->getTaskQueue() === $taskQueue) {
                    return $response;
                }
            }
            \usleep(200_000);
        } while (\microtime(true) < $deadline);

        self::fail(\sprintf('The server has no worker heartbeat for the task queue "%s".', $taskQueue));
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_SdkIdentity')]
    public function handle(bool $continued = false)
    {
        if ($continued) {
            return 'done';
        }

        yield Workflow::newUntypedChildWorkflowStub('Extra_Workflow_SdkIdentityChild')->execute();

        return yield Workflow::continueAsNew('Extra_Workflow_SdkIdentity', [true]);
    }
}

#[WorkflowInterface]
class ChildWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_SdkIdentityChild')]
    public function handle(): string
    {
        return 'child';
    }
}

#[WorkflowInterface]
class BlockedWorkflow
{
    private bool $exit = false;

    #[WorkflowMethod(name: 'Extra_Workflow_SdkIdentityBlocked')]
    public function handle()
    {
        yield Workflow::await(fn(): bool => $this->exit);
    }

    #[SignalMethod]
    public function exit(): void
    {
        $this->exit = true;
    }
}
