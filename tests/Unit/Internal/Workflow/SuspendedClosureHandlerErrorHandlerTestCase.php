<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\SuspendedClosureHandlerErrorHandler;

use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\Request\ExecuteActivity;
use Temporal\Internal\Transport\Router\InvokeSignal;
use Temporal\Internal\Transport\Router\StartWorkflow;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\Transport\Command\Server\ServerRequest;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class SuspendedClosureHandlerErrorHandlerTestCase extends TestCase
{
    private WorkerFactoryMock $factory;
    private ServiceContainer $services;
    private array $deprecations = [];

    public function testASuspendedClosureSignalHandlerDoesNotTurnLaterDeprecationsIntoFailures(): void
    {
        $this->start();

        $this->signal('hold');
        $this->signal('go');

        self::assertSame([ExecuteActivity::class], $this->commandClasses());
        self::assertSame([
            'Using implicit activity methods is deprecated. Explicitly mark activity method '
            . ImplicitActivity::class . '::run with #[Temporal\Activity\ActivityMethod] attribute instead.',
        ], $this->deprecations);
    }

    protected function setUp(): void
    {
        \set_error_handler(function (int $type, string $message): bool {
            $this->deprecations[] = $message;

            return true;
        }, \E_USER_DEPRECATED);
    }

    protected function tearDown(): void
    {
        foreach ($this->services->running as $process) {
            $process->destroy();
        }

        Workflow::setCurrentContext(null);
        \restore_error_handler();
    }

    private function start(): void
    {
        $this->factory = new WorkerFactoryMock(DataConverter::createDefault());
        $this->services = ServiceContainer::fromWorkerFactory(
            $this->factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new StderrLogger(),
        );
        $this->services->workflows->add($this->services->workflowsReader->fromClass(HoldingWorkflow::class), false);

        (new StartWorkflow($this->services))->handle(
            new ServerRequest(
                name: 'StartWorkflow',
                info: new TickInfo(new \DateTimeImmutable()),
                options: ['info' => [
                    'WorkflowExecution' => ['ID' => 'workflow-id', 'RunID' => 'run-id'],
                    'WorkflowType' => ['Name' => 'Holding'],
                    'Namespace' => 'default',
                    'TaskQueue' => 'task-queue',
                ]],
                payloads: EncodedValues::empty(),
                id: 'run-id',
            ),
            [],
            new Deferred(),
        );
        $this->factory->tick();
    }

    private function signal(string $name): void
    {
        (new InvokeSignal($this->services->running))->handle(
            new ServerRequest(
                name: 'InvokeSignal',
                info: new TickInfo(new \DateTimeImmutable()),
                options: ['name' => $name, 'runId' => 'run-id'],
                payloads: EncodedValues::empty(),
                id: 'run-id',
            ),
            [],
            new Deferred(),
        );
        $this->factory->tick();
    }

    private function commandClasses(): array
    {
        $classes = [];
        foreach ($this->factory->getQueue() as $command) {
            $classes[] = $command::class;
        }

        return $classes;
    }
}

#[ActivityInterface(prefix: 'Implicit.')]
final class ImplicitActivity
{
    public function run(): string
    {
        return 'result';
    }
}

#[WorkflowInterface]
final class HoldingWorkflow
{
    private bool $go = false;

    #[WorkflowMethod(name: 'Holding')]
    public function handle(): string
    {
        Workflow::registerSignal('hold', static function (): void {
            Workflow::await(static fn(): bool => false);
        });

        Workflow::await(fn(): bool => $this->go);

        return Workflow::newActivityStub(
            ImplicitActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(5),
        )->run();
    }

    #[SignalMethod]
    public function go(): void
    {
        $this->go = true;
    }
}
