<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\WorkflowInstance;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\Request\CompleteWorkflow;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Process;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class WorkflowReflectionExceptionTestCase extends TestCase
{
    public function testAReflectionExceptionFromAWorkflowMethodIsWrappedByDefault(): void
    {
        $failure = $this->runWorkflowFailure();

        self::assertSame(\BadMethodCallException::class, $failure::class);
        self::assertSame('missing', $failure->getMessage());
        self::assertSame(\ReflectionException::class, $failure->getPrevious()::class);
    }

    public function testAReflectionExceptionFromAWorkflowMethodIsKeptWithTheFlag(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = true;

        $failure = $this->runWorkflowFailure();

        self::assertSame(\ReflectionException::class, $failure::class);
        self::assertSame('missing', $failure->getMessage());
    }

    protected function tearDown(): void
    {
        FeatureFlags::$keepHandlerBodyErrors = false;
        Workflow::setCurrentContext(null);
    }

    private function runWorkflowFailure(): \Throwable
    {
        $factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider([]),
            new StderrLogger(),
        );
        $workflow = new ReflectionExceptionWorkflow();
        $reflection = new \ReflectionClass($workflow);
        $instance = new WorkflowInstance(
            new WorkflowPrototype('ReflectionExceptionWorkflow', $reflection->getMethod('handle'), $reflection),
            $workflow,
        );
        $context = new WorkflowContext($services, $services->client, $instance, new Input(), EncodedValues::empty());
        (new Process($services, 'run-id', $instance))->initAndStart($context, $instance, false);
        $factory->tick();

        $commands = \iterator_to_array($factory->getQueue(), false);
        self::assertCount(1, $commands);
        self::assertInstanceOf(CompleteWorkflow::class, $commands[0]);

        return $commands[0]->getFailure();
    }
}

#[WorkflowInterface]
final class ReflectionExceptionWorkflow
{
    #[WorkflowMethod(name: 'ReflectionExceptionWorkflow')]
    public function handle(): void
    {
        throw new \ReflectionException('missing');
    }
}
