<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\WorkflowInstance;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Process;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[CoversClass(ScopeContext::class)]
final class ScopeContextTestCase extends TestCase
{
    public function testFlagsAndTraceLiveOnTheRootContext(): void
    {
        $workflow = (new \ReflectionClass(ReadonlyProbeWorkflow::class))->newInstanceWithoutConstructor();
        $factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider([]),
            new StderrLogger(),
        );
        $reflection = new \ReflectionClass($workflow);
        $prototype = new WorkflowPrototype('ReadonlyProbeWorkflow', $reflection->getMethod('handle'), $reflection);
        $prototype->setHasInitializer(true);
        $instance = new WorkflowInstance($prototype, $workflow);
        $context = new WorkflowContext($services, $services->client, $instance, new Input(), EncodedValues::empty());

        $process = new Process($services, 'run-id', $instance);
        $process->initAndStart($context, $instance, false);
        $factory->tick();

        $this->assertInstanceOf(ScopeContext::class, $workflow->initContext);
        $this->assertTrue($workflow->readonlyInInit);
        $this->assertFalse($workflow->initContext->isReadonly());
        $this->assertFalse($workflow->readonlyInHandle);
        $this->assertTrue($context->isReadonly());
        $this->assertInstanceOf(ScopeContext::class, $workflow->asyncContext);
        $this->assertNotSame($workflow->traceBeforeAsync, $process->getContext()->getStackTrace());
        $this->assertSame($process->getContext()->getStackTrace(), $workflow->asyncContext->getStackTrace());

        $trace = $process->getContext()->getStackTrace();
        $process->destroy();

        $this->assertFalse($workflow->handleContext->isReadonly());
        $this->assertSame($trace, $workflow->handleContext->getStackTrace());
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }
}

#[WorkflowInterface]
final class ReadonlyProbeWorkflow
{
    public ?WorkflowContext $initContext = null;
    public ?bool $readonlyInInit = null;
    public ?bool $readonlyInHandle = null;
    public ?WorkflowContext $handleContext = null;
    public ?string $traceBeforeAsync = null;
    public ?WorkflowContext $asyncContext = null;

    #[WorkflowInit]
    public function __construct()
    {
        $context = Workflow::getCurrentContext();
        \assert($context instanceof WorkflowContext);
        $this->initContext = $context;
        $this->readonlyInInit = $context->isReadonly();
    }

    #[WorkflowMethod(name: 'ReadonlyProbeWorkflow')]
    public function handle(): \Generator
    {
        $context = Workflow::getCurrentContext();
        \assert($context instanceof WorkflowContext);
        $this->handleContext = $context;
        $this->readonlyInHandle = $context->isReadonly();
        $this->traceBeforeAsync = $context->getStackTrace();

        yield Workflow::async(function (): \Generator {
            $context = Workflow::getCurrentContext();
            \assert($context instanceof WorkflowContext);
            $this->asyncContext = $context;

            yield Workflow::await(static fn(): bool => false);
        });
    }
}
