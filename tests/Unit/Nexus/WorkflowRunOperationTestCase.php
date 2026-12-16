<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\Attributes\DataProvider;
use Spiral\Attributes\AttributeReader;
use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Internal\Nexus\NexusLinkConverter;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Handler\Internal\MethodOperationHandler;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\OperationState;
use PHPUnit\Framework\MockObject\MockObject;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\WorkflowIdConflictPolicy;
use Temporal\Internal\Nexus\NexusContext;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Internal\WorkflowRunOperationToken;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\NexusClient;
use Temporal\Nexus\NexusOperationContext;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Nexus\WorkflowRunOperation;
use Temporal\Tests\Nexus\Fixtures\Service\GreetingService;
use Temporal\Tests\Nexus\Support\ExceptionAssertions;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowRunInterface;

#[CoversClass(WorkflowRunOperation::class)]
#[CoversClass(NexusClient::class)]
#[CoversClass(MethodOperationHandler::class)]
final class WorkflowRunOperationTestCase extends AbstractUnit
{
    use ExceptionAssertions;

    private const NS = 'sample-ns';
    private const WID = 'sample-wid';

    /** @var WorkflowClientInterface&MockObject */
    private WorkflowClientInterface $client;

    private EnvironmentInterface $env;

    private ?WorkflowOptions $startOptions = null;

    public function testStartReturnsAsyncTokenAndStartsWorkflow(): void
    {
        $stub = $this->createMock(WorkflowStubInterface::class);
        $this->client->expects(self::once())
            ->method('newWorkflowStub')
            ->willReturnCallback(function (string $class, ?WorkflowOptions $options = null) use ($stub) {
                $this->startOptions = $options;
                return $stub;
            });
        $this->client->expects(self::once())
            ->method('start')
            ->with($stub, 42)
            ->willReturn($this->createMock(WorkflowRunInterface::class));

        $client = new NexusClient(new OperationStartDetails(
            requestId: 'req-1',
            callbackUrl: 'https://callback.example/done',
            callbackHeaders: ['X-Caller' => 'demo'],
            links: [],
        ));

        $info = $client->startWorkflow(
            FakeWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(self::WID),
            42,
        )->info;

        $expectedToken = WorkflowRunOperationToken::generate(self::NS, self::WID);
        self::assertSame(OperationState::Running, $info->state);
        self::assertSame($expectedToken, $info->token);
        self::assertSame(self::WID, $this->startOptions->workflowId);
        self::assertSame('req-1', $this->startOptions->requestId);
        self::assertCount(1, $this->startOptions->completionCallbacks);
        $callback = $this->startOptions->completionCallbacks[0];
        self::assertSame('https://callback.example/done', $callback->url);
        self::assertSame(
            [
                'X-Caller' => 'demo',
                'Nexus-Operation-Token' => $expectedToken,
                'Nexus-Operation-Id' => $expectedToken,
            ],
            $callback->headers,
        );
    }

    public function testStartPreservesCallerProvidedTokenHeaders(): void
    {
        $options = $this->startWorkflow(
            WorkflowOptions::new()->withWorkflowId(self::WID),
            new OperationStartDetails(
                requestId: 'req-1',
                callbackUrl: 'https://callback.example/done',
                callbackHeaders: [
                    'nexus-operation-token' => 'caller-token',
                    'Nexus-Operation-Id' => 'caller-id',
                ],
                links: [],
            ),
        );

        self::assertSame(
            ['nexus-operation-token' => 'caller-token', 'Nexus-Operation-Id' => 'caller-id'],
            $options->completionCallbacks[0]->headers,
        );
    }

    public function testStartWithoutCallbackOmitsCompletionCallback(): void
    {
        $options = $this->startWorkflow(WorkflowOptions::new()->withWorkflowId(self::WID));

        self::assertSame([], $options->completionCallbacks);
        self::assertSame('req-no-cb', $options->requestId);
    }

    public function testStartUsesNexusContextTaskQueueByDefault(): void
    {
        $options = $this->startWorkflow(WorkflowOptions::new()->withWorkflowId(self::WID));

        self::assertSame('tq', $options->taskQueue);
    }

    public function testStartPreservesUserProvidedTaskQueue(): void
    {
        $options = $this->startWorkflow(
            WorkflowOptions::new()->withWorkflowId(self::WID)->withTaskQueue('explicit-queue'),
        );

        self::assertSame('explicit-queue', $options->taskQueue);
    }

    public function testSecondWorkflowStartIsRejected(): void
    {
        $this->client->method('newWorkflowStub')->willReturn($this->createMock(WorkflowStubInterface::class));
        $this->client->expects(self::once())
            ->method('start')
            ->willReturn($this->createMock(WorkflowRunInterface::class));
        $client = new NexusClient(
            new OperationStartDetails(requestId: 'req-1', callbackUrl: null, callbackHeaders: [], links: []),
        );
        $client->startWorkflow(FakeWorkflow::class, WorkflowOptions::new()->withWorkflowId(self::WID));

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage('A Nexus operation can start only one workflow.');

        $client->startWorkflow(FakeWorkflow::class, WorkflowOptions::new()->withWorkflowId('other-wid'));
    }

    public function testStartAddsSelfLinkToOperationContext(): void
    {
        $run = $this->createMock(WorkflowRunInterface::class);
        $run->method('getExecution')->willReturn(new WorkflowExecution(self::WID, 'run-xyz'));
        $this->client->method('newWorkflowStub')->willReturn($this->createMock(WorkflowStubInterface::class));
        $this->client->method('start')->willReturn($run);

        $client = new NexusClient(
            new OperationStartDetails(requestId: 'req-1', callbackUrl: null, callbackHeaders: [], links: []),
        );
        $client->startWorkflow(FakeWorkflow::class, WorkflowOptions::new()->withWorkflowId(self::WID));

        $links = Nexus::getCurrentOperationContext()->links->all();
        self::assertCount(1, $links);
        self::assertSame(NexusLinkConverter::TYPE_WORKFLOW_EVENT, $links[0]->type);
        self::assertSame(
            'temporal:///namespaces/sample-ns/workflows/sample-wid/run-xyz/history?referenceType=EventReference&eventType=WorkflowExecutionStarted',
            $links[0]->uri,
        );
    }

    public static function conflictPolicies(): iterable
    {
        yield 'not set' => [null, WorkflowIdConflictPolicy::Unspecified];
        yield 'Fail' => [WorkflowIdConflictPolicy::Fail, WorkflowIdConflictPolicy::Fail];
        yield 'UseExisting' => [WorkflowIdConflictPolicy::UseExisting, WorkflowIdConflictPolicy::UseExisting];
    }

    #[DataProvider('conflictPolicies')]
    public function testStartKeepsConflictPolicyAndAttachesOnConflictOptions(
        ?WorkflowIdConflictPolicy $policy,
        WorkflowIdConflictPolicy $expected,
    ): void {
        $handleOptions = WorkflowOptions::new()->withWorkflowId(self::WID);
        if ($policy !== null) {
            $handleOptions = $handleOptions->withWorkflowIdConflictPolicy($policy);
        }

        $options = $this->startWorkflow($handleOptions);

        self::assertSame($expected, $options->workflowIdConflictPolicy);
        self::assertNotNull($options->onConflictOptions);
    }

    public function testCancelUsesTokenWorkflowIdAndIgnoresTokenNamespace(): void
    {
        $this->expectWorkflowCancel();

        WorkflowRunOperation::cancel(WorkflowRunOperationToken::generate('other-ns', self::WID));
    }

    public function testCancelRejectsBadTokenAsBadRequest(): void
    {
        $e = self::assertThrown(
            HandlerException::class,
            static fn() => WorkflowRunOperation::cancel('not-a-real-token'),
        );
        self::assertSame(ErrorType::BadRequest, $e->errorType);
        self::assertFalse($e->isRetryable());
        self::assertSame('failed to parse operation token', $e->getMessage());
    }

    public function testHandlerWithoutCancelRoutineAutoCancelsWorkflowRun(): void
    {
        $this->expectWorkflowCancel();

        $service = new GreetingService(static fn(string $n): string => $n);
        $this->handlerFor($service, 'sayHello2')->cancel(
            new OperationContext(service: 'svc', operation: 'sayHello2', env: $this->env),
            new OperationCancelDetails(operationToken: WorkflowRunOperationToken::generate(self::NS, self::WID)),
        );
    }

    protected function setUp(): void
    {
        $this->env = new Environment();
        $this->client = $this->createMock(WorkflowClientInterface::class);
        Nexus::setCurrentContext(new NexusContext(
            operation: new NexusOperationContext(self::NS, 'tq'),
            workflowClient: $this->client,
            current: new OperationContext(service: 'svc', operation: 'op', env: $this->env),
        ));
    }

    protected function tearDown(): void
    {
        Nexus::setCurrentContext(null);
    }

    private function expectWorkflowCancel(): void
    {
        $stub = $this->createMock(WorkflowStubInterface::class);
        $stub->expects(self::once())->method('cancel');
        $this->client->expects(self::once())
            ->method('newUntypedRunningWorkflowStub')
            ->with(self::WID)
            ->willReturn($stub);
    }

    private function handlerFor(object $service, string $operation): MethodOperationHandler
    {
        $prototype = (new NexusServiceReader(new AttributeReader()))->fromHandler($service::class);

        return new MethodOperationHandler($service, $prototype->getOperations()[$operation]->handler);
    }

    private function startWorkflow(
        WorkflowOptions $handleOptions,
        ?OperationStartDetails $details = null,
    ): WorkflowOptions {
        $stub = $this->createMock(WorkflowStubInterface::class);
        $this->client->method('newWorkflowStub')->willReturnCallback(
            function (string $class, ?WorkflowOptions $options = null) use ($stub) {
                $this->startOptions = $options;
                return $stub;
            },
        );
        $this->client->method('start')->willReturn($this->createMock(WorkflowRunInterface::class));

        $client = new NexusClient(
            $details ?? new OperationStartDetails(requestId: 'req-no-cb', callbackUrl: null, callbackHeaders: [], links: []),
        );
        $client->startWorkflow(FakeWorkflow::class, $handleOptions);

        self::assertNotNull($this->startOptions);
        return $this->startOptions;
    }
}

final class FakeWorkflow {}
