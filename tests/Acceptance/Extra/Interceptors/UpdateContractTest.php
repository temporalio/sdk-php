<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Interceptors\UpdateContract;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Interceptor\PipelineProvider;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\WorkflowInboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Interceptor\WorkflowInboundCallsInterceptor;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(pipelineProvider: [WorkerServices::class, 'interceptors'])]
class UpdateContractTest extends TestCase
{
    #[Test]
    public function interceptorCodeAfterNextRunsBeforeTheUpdateBody(
        #[Stub('Extra_Interceptors_UpdateContract')] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
    ): void {
        self::assertSame('handled:payload', $stub->update('suspendingUpdate', 'payload')->getValue(0));

        $stub->signal('exit');
        $stub->getResult();

        $commands = [];
        foreach ($client->getWorkflowHistory($stub->getExecution()) as $event) {
            if ($event->hasWorkflowPropertiesModifiedEventAttributes()) {
                $commands[] = 'WorkflowPropertiesModified';
            }
            if ($event->hasTimerStartedEventAttributes()) {
                $commands[] = 'TimerStarted';
            }
        }

        self::assertSame(['WorkflowPropertiesModified', 'TimerStarted'], $commands);
    }
}

class WorkerServices
{
    public static function interceptors(): PipelineProvider
    {
        return new SimplePipelineProvider([
            new MemoAfterUpdateInterceptor(),
        ]);
    }
}

class MemoAfterUpdateInterceptor implements WorkflowInboundCallsInterceptor
{
    use WorkflowInboundCallsInterceptorTrait;

    public function handleUpdate(UpdateInput $input, callable $next): mixed
    {
        try {
            return $next($input);
        } finally {
            Workflow::upsertMemo(['update' => $input->updateId]);
        }
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    private bool $exit = false;

    #[WorkflowMethod(name: 'Extra_Interceptors_UpdateContract')]
    public function handle(): void
    {
        Workflow::await(fn(): bool => $this->exit);
    }

    #[Workflow\UpdateMethod(name: 'suspendingUpdate')]
    public function suspendingUpdate(string $value): string
    {
        Workflow::timer(1);

        return 'handled:' . $value;
    }

    #[Workflow\SignalMethod(name: 'exit')]
    public function exit(): void
    {
        $this->exit = true;
    }
}
