<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use Internal\Destroy\Destroyable;
use Psr\Log\NullLogger;
use React\Promise\Deferred;
use Spiral\Attributes\AnnotationReader;
use Spiral\Attributes\AttributeReader;
use Spiral\Attributes\Composite\SelectiveReader;
use Spiral\Attributes\ReaderInterface;
use Temporal\Common\Uuid;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptorInterface;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\Reader\WorkflowReader;
use Temporal\Internal\Declaration\WorkflowInstance\QueryDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\SignalDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\UpdateDispatcher;
use Temporal\Internal\Declaration\WorkflowInstanceInterface;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Queue\QueueInterface;
use Temporal\Internal\Repository\Identifiable;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\ClientInterface;
use Temporal\Internal\Transport\Router\StartWorkflow;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\Requests\StartWorkflow as Request;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\LoopInterface;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInfo;

final class StartWorkflowTestCase extends AbstractUnit
{
    private ServiceContainer $services;
    private StartWorkflow $router;
    private WorkflowContext $workflowContext;
    private MarshallerInterface $marshaller;

    #[\Testo\Test]
    public function testWorkflowIsStartedAndRunning(): void
    {
        $request = new Request($runId = Uuid::v4(), DummyWorkflow::class, EncodedValues::fromValues([]));

        $workflowInfo = new WorkflowInfo();
        $workflowInfo->type->name = 'DummyWorkflow';
        $workflowInfo->execution = new WorkflowExecution('123', (string) $request->getID());

        $this->marshaller->expects('unmarshal')->times(1)->returns(new Input($workflowInfo));

        $this->router->handle($request, [], new Deferred());
        \Testo\Assert::notNull($this->services->running->find($runId));
        \Testo\Assert::notNull($this->services->running->find($workflowInfo->execution->getRunID()));
    }

    #[\Testo\Test]
    public function testRequestRunId(): void
    {
        $request = new Request($runId = Uuid::v4(), DummyWorkflow::class, EncodedValues::fromValues([]));

        \Testo\Assert::same($request->getID(), $runId);
    }

    #[\Testo\Test]
    public function testStartingAlreadyRunningWorkflow(): void
    {
        $request = new Request(Uuid::v4(), DummyWorkflow::class, EncodedValues::fromValues([]));

        $workflowInfo = new WorkflowInfo();
        $workflowInfo->type->name = 'DummyWorkflow';
        $workflowInfo->execution = new WorkflowExecution('123', (string) $request->getID());
        $this->services->running->add($this->createIdentifiable($request->getID()));

        $this->marshaller->expects('unmarshal')->times(1)->returns(new Input($workflowInfo));

        \Testo\Expect::exception(\OutOfBoundsException::class);

        $this->router->handle($request, [], new Deferred());
    }

    #[\Testo\Test]
    public function testUnknownWorkflowWithoutDynamicWorkflowThrows(): void
    {
        $request = new Request($runId = Uuid::v4(), 'UnknownWorkflow', EncodedValues::fromValues([]));

        $workflowInfo = new WorkflowInfo();
        $workflowInfo->type->name = 'UnknownWorkflow';
        $workflowInfo->execution = new WorkflowExecution('123', $runId);

        $this->marshaller->expects('unmarshal')->times(1)->returns(new Input($workflowInfo));

        try {
            $this->router->handle($request, [], new Deferred());
            \Testo\Assert::fail('An unknown workflow type must be rejected.');
        } catch (\OutOfRangeException $e) {
            \Testo\Assert::same($e->getMessage(), 'Workflow with the specified name "UnknownWorkflow" was not registered');
        }
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $workflow = new \stdClass();
        $prototype = new WorkflowPrototype('std-class', null, new \ReflectionClass($workflow));
        $dataConverter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $this->marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $wfInstance = \JMac\Testing\Double::for(WorkflowInstanceInterface::class, Destroyable::class);
        $wfInstance->allows('getQueryDispatcher')->returns(new QueryDispatcher($prototype, $workflow));
        $wfInstance->allows('getSignalDispatcher')->returns(new SignalDispatcher($prototype, $workflow));
        $wfInstance->allows('getUpdateDispatcher')->returns(new UpdateDispatcher($prototype, $workflow));

        $this->services = new ServiceContainer(
            \JMac\Testing\Double::for(LoopInterface::class),
            \JMac\Testing\Double::for(EnvironmentInterface::class),
            \JMac\Testing\Double::for(ClientInterface::class),
            \JMac\Testing\Double::for(ReaderInterface::class),
            \JMac\Testing\Double::for(QueueInterface::class),
            $this->marshaller,
            $dataConverter,
            \JMac\Testing\Double::for(ExceptionInterceptorInterface::class),
            new SimplePipelineProvider(),
            new NullLogger(),
        );
        $workflowReader = new WorkflowReader(new SelectiveReader([new AnnotationReader(), new AttributeReader()]));
        $this->services->workflows->add($workflowReader->fromClass(DummyWorkflow::class));
        $this->router = new StartWorkflow($this->services);
        $this->workflowContext = new WorkflowContext(
            $this->services,
            $this->services->client->fork(),
            $wfInstance,
            new Input(),
            EncodedValues::empty(),
        );
    }

    private function createIdentifiable(string $id): Identifiable
    {
        return new class($id) implements Identifiable {
            public function __construct(
                private string $id,
            ) {}

            public function getID(): string
            {
                return $this->id;
            }
        };
    }
}
