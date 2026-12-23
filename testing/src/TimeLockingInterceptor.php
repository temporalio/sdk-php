<?php

declare(strict_types=1);

namespace Temporal\Testing;

use Google\Protobuf\Timestamp;
use Temporal\Api\Common\V1\WorkflowExecution;
use Temporal\Api\Workflowservice\V1\DescribeWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryRequest;
use Temporal\Api\Workflowservice\V1\PollWorkflowExecutionUpdateRequest;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionRequest;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\Update\LifecycleStage;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Client\CanceledException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Interceptor\Trait\WorkflowClientCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowClient\GetResultInput;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;

final class TimeLockingInterceptor implements WorkflowClientCallsInterceptor, GrpcClientInterceptor
{
    use WorkflowClientCallsInterceptorTrait;

    private const UPDATE_POLL_SECONDS = 1;

    public function __construct(
        private readonly TestService $testService,
    ) {}

    public function interceptCall(string $method, object $arg, ContextInterface $ctx, callable $next): object
    {
        $execution = match (true) {
            $arg instanceof UpdateWorkflowExecutionRequest => $arg->getWorkflowExecution(),
            $arg instanceof PollWorkflowExecutionUpdateRequest => $arg->getUpdateRef()?->getWorkflowExecution(),
            default => null,
        };
        if ($execution === null || $arg->getWaitPolicy()?->getLifecycleStage() !== LifecycleStage::StageCompleted->value) {
            return $next($method, $arg, $ctx);
        }

        $deadline = $ctx->getDeadline();
        while (true) {
            $pollDeadline = new \DateTimeImmutable('+' . self::UPDATE_POLL_SECONDS . ' seconds');
            $isLastPoll = $deadline !== null && $deadline <= $pollDeadline;

            try {
                return $next($method, $arg, $ctx->withDeadline($isLastPoll ? $deadline : $pollDeadline));
            } catch (TimeoutException|CanceledException $e) {
                if ($isLastPoll) {
                    throw $e;
                }
            }

            $this->skipToNextTimer($arg->getNamespace(), $execution, $ctx, $next);
        }
    }

    public function getResult(GetResultInput $input, callable $next): ?ValuesInterface
    {
        $this->testService->unlockTimeSkipping();

        try {
            return $next($input);
        } finally {
            $this->testService->lockTimeSkipping();
        }
    }

    private function skipToNextTimer(string $namespace, WorkflowExecution $execution, ContextInterface $ctx, callable $next): void
    {
        $description = $next(
            'DescribeWorkflowExecution',
            (new DescribeWorkflowExecutionRequest())->setNamespace($namespace)->setExecution($execution),
            $ctx,
        );
        if (\count($description->getPendingActivities()) > 0) {
            return;
        }

        $fireTimes = $this->pendingTimers($namespace, $execution, $ctx, $next);
        if ($fireTimes !== []) {
            $this->testService->unlockTimeSkippingWithSleepUntil(\min($fireTimes));
        }
    }

    /**
     * @return array<string, int>
     */
    private function pendingTimers(string $namespace, WorkflowExecution $execution, ContextInterface $ctx, callable $next): array
    {
        $request = (new GetWorkflowExecutionHistoryRequest())->setNamespace($namespace)->setExecution($execution);
        $fireTimes = [];

        do {
            $response = $next('GetWorkflowExecutionHistory', $request, $ctx);
            foreach ($response->getHistory()?->getEvents() ?? [] as $event) {
                $started = $event->getTimerStartedEventAttributes();
                if ($started !== null) {
                    $startTime = $event->getEventTime() ?? new Timestamp();
                    $timeout = $started->getStartToFireTimeout();
                    $nanos = $startTime->getNanos() + (int) $timeout?->getNanos();
                    $fireTimes[$started->getTimerId()] = (int) $startTime->getSeconds()
                        + (int) $timeout?->getSeconds()
                        + (int) \ceil($nanos / 1_000_000_000);
                }

                $closed = $event->getTimerFiredEventAttributes() ?? $event->getTimerCanceledEventAttributes();
                if ($closed !== null) {
                    unset($fireTimes[$closed->getTimerId()]);
                }
            }

            $request->setNextPageToken($response->getNextPageToken());
        } while ($response->getNextPageToken() !== '');

        return $fireTimes;
    }
}
