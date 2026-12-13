<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\SdkIdentity;

use PHPUnit\Framework\Attributes\Test;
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
    private const ROADRUNNER_BASELINE_SDK_VERSION = '2.5.0';
    private const HEARTBEAT_WAIT_SECONDS = 15;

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
        self::assertNotSame(0, $response->getWorkers()->count());

        /** @var WorkerInfo $info */
        foreach ($response->getWorkersInfo() as $info) {
            self::assertHeartbeatReportsPhpSdk($info->getWorkerHeartbeat());
        }

        /** @var WorkerListInfo $worker */
        foreach ($response->getWorkers() as $worker) {
            self::assertSame(SdkVersion::SDK_NAME, $worker->getSdkName());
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
            self::assertSame(SdkVersion::SDK_NAME, $trace->getSdk()->getName());
            self::assertSame(SdkVersion::getSdkVersion(), $trace->getSdk()->getVersion());
        } finally {
            $stub->signal('exit');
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
        self::assertSame(SdkVersion::SDK_NAME, $metadata[0]->getSdkName());
        self::assertSame(self::expectedWorkerSdkVersion(), $metadata[0]->getSdkVersion());
        foreach ($metadata as $item) {
            self::assertContains($item->getSdkName(), ['', SdkVersion::SDK_NAME]);
            self::assertContains($item->getSdkVersion(), ['', self::expectedWorkerSdkVersion()]);
        }
    }

    private static function assertHeartbeatReportsPhpSdk(WorkerHeartbeat $heartbeat): void
    {
        self::assertSame(SdkVersion::SDK_NAME, $heartbeat->getSdkName());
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
