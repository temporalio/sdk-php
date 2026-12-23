<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\TestCase;
use Temporal\Activity\ActivityOptions;
use React\Promise\Deferred;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\WorkflowInboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Interceptor\WorkflowInboundCallsInterceptor;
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

final class UpdateInterceptorCommandOrderTestCase extends TestCase
{
    public function testUpdateInterceptorCodeAfterNextRunsAfterAPlainHandlerBody(): void
    {
        $factory = new WorkerFactoryMock(DataConverter::createDefault());
        $services = ServiceContainer::fromWorkerFactory(
            $factory,
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider([new MemoAfterUpdateInterceptor()]),
            new StderrLogger(),
        );
        $workflow = new IdleUpdateWorkflow();
        $reflection = new \ReflectionClass($workflow);
        $instance = new WorkflowInstance(
            new WorkflowPrototype('IdleUpdateWorkflow', $reflection->getMethod('handle'), $reflection),
            $workflow,
        );
        $context = new WorkflowContext($services, $services->client, $instance, new Input(), EncodedValues::empty());
        (new Process($services, 'run-id', $instance))->initAndStart($context, $instance, false);
        $factory->tick();

        $updates = $instance->getUpdateDispatcher();
        $updates->addUpdateHandler('update', $workflow->update(...), null, '');
        $resolver = new Deferred();
        $result = null;
        $resolver->promise()->then(static function (mixed $value) use (&$result): void {
            $result = $value;
        });
        $updates->findUpdateHandler('update')(
            new UpdateInput('update', 'update-id', $context->getInfo(), EncodedValues::empty(), Header::empty(), false),
            $resolver,
        );
        $factory->tick();

        $commands = [];
        foreach ($factory->getQueue() as $command) {
            $commands[] = $command->getName();
        }
        self::assertSame(['ExecuteActivity', 'UpsertMemo'], $commands);
        self::assertSame(43, $result);
    }

    protected function tearDown(): void
    {
        Workflow::setCurrentContext(null);
    }
}

final class MemoAfterUpdateInterceptor implements WorkflowInboundCallsInterceptor
{
    use WorkflowInboundCallsInterceptorTrait;

    public function handleUpdate(UpdateInput $input, callable $next): mixed
    {
        try {
            return $next($input) + 1;
        } finally {
            Workflow::upsertMemo(['received' => $input->updateId]);
        }
    }
}

#[WorkflowInterface]
final class IdleUpdateWorkflow
{
    #[WorkflowMethod(name: 'IdleUpdateWorkflow')]
    public function handle(): void
    {
        Workflow::await(static fn(): bool => false);
    }

    public function update(): int
    {
        Workflow::newUntypedActivityStub(
            ActivityOptions::new()->withStartToCloseTimeout(1),
        )->executeAsync('Activity');

        return 42;
    }
}
