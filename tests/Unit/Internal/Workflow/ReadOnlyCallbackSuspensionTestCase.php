<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptor;
use React\Promise\Deferred;
use Temporal\Exception\IllegalStateException;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\WorkflowInstance;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Workflow\Input;
use Temporal\Internal\Workflow\Process\Process;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class ReadOnlyCallbackSuspensionTestCase extends TestCase
{
    private WorkerFactoryMock $factory;

    public function testASideEffectCallbackCannotSuspendTheWorkflow(): void
    {
        $workflow = new SuspendingSideEffectWorkflow();
        $this->start($workflow);

        self::assertInstanceOf(IllegalStateException::class, $workflow->sideEffectError);
        self::assertSame(
            'Workflow calls that send commands are not allowed inside read-only callbacks.',
            $workflow->sideEffectError->getMessage(),
        );
    }

    public function testASignalHandlerCanCreateACommandWhileTheWorkflowWaitsInsideASideEffect(): void
    {
        $workflow = new SuspendingSideEffectWorkflow();
        $instance = $this->start($workflow);

        $instance->getSignalDispatcher()->addSignalHandler('release', $workflow->release(...), '');
        $instance->getSignalDispatcher()->getSignalHandler('release')(EncodedValues::empty(), Header::empty());
        $this->factory->tick();

        self::assertTrue($workflow->signalHandled);
        self::assertNull($workflow->signalError);
    }

    public function testAnAwaitPredicateCannotSuspendTheWorkflow(): void
    {
        $workflow = new SuspendingPredicateWorkflow();
        $this->start($workflow);

        self::assertInstanceOf(IllegalStateException::class, $workflow->predicateError);
        self::assertSame(
            'Workflow calls that send commands are not allowed inside read-only callbacks.',
            $workflow->predicateError->getMessage(),
        );
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }

    private function start(object $workflow): WorkflowInstance
    {
        $this->factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $this->factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider([]),
            new StderrLogger(),
        );

        $reflection = new \ReflectionClass($workflow);
        $prototype = new WorkflowPrototype(
            $reflection->getShortName(),
            $reflection->getMethod('handle'),
            $reflection,
        );

        $instance = new WorkflowInstance($prototype, $workflow);
        $context = new WorkflowContext(
            $services,
            $services->client,
            $instance,
            new Input(),
            EncodedValues::empty(),
        );
        $process = new Process($services, 'run-id', $instance);
        $process->initAndStart($context, $instance, false);
        $this->factory->tick();

        return $instance;
    }
}

#[WorkflowInterface]
final class SuspendingSideEffectWorkflow
{
    public ?\Throwable $sideEffectError = null;
    public ?\Throwable $signalError = null;
    public bool $signalHandled = false;
    private bool $released = false;

    #[WorkflowMethod(name: 'SuspendingSideEffectWorkflow')]
    public function handle(): void
    {
        Workflow::sideEffect(function (): int {
            try {
                Workflow::await(fn(): bool => $this->released);
            } catch (\Throwable $e) {
                $this->sideEffectError = $e;
            }

            return 1;
        });

        Workflow::await(static fn(): bool => false);
    }

    public function release(): void
    {
        $this->signalHandled = true;

        try {
            Workflow::timer(5);
        } catch (\Throwable $e) {
            $this->signalError = $e;
        }
    }
}

#[WorkflowInterface]
final class SuspendingPredicateWorkflow
{
    public ?\Throwable $predicateError = null;

    #[WorkflowMethod(name: 'SuspendingPredicateWorkflow')]
    public function handle(): void
    {
        $gate = new Deferred();

        try {
            Workflow::await(static function () use ($gate): bool {
                Workflow::await($gate->promise());

                return true;
            });
        } catch (\Throwable $e) {
            $this->predicateError = $e;
        }
    }
}
