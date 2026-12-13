<?php

declare(strict_types=1);

namespace Temporal\Testing;

use Temporal\Api\Workflowservice\V1\PollWorkflowExecutionUpdateRequest;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionRequest;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\Update\LifecycleStage;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Interceptor\GrpcClientInterceptor;
use Temporal\Interceptor\Trait\WorkflowClientCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowClient\GetResultInput;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;

final class TimeLockingInterceptor implements WorkflowClientCallsInterceptor, GrpcClientInterceptor
{
    use WorkflowClientCallsInterceptorTrait;

    public function __construct(
        private readonly TestService $testService,
    ) {}

    public function interceptCall(string $method, object $arg, ContextInterface $ctx, callable $next): object
    {
        $waitsForUpdateResult = ($arg instanceof UpdateWorkflowExecutionRequest || $arg instanceof PollWorkflowExecutionUpdateRequest)
            && $arg->getWaitPolicy()?->getLifecycleStage() === LifecycleStage::StageCompleted->value;
        if (!$waitsForUpdateResult) {
            return $next($method, $arg, $ctx);
        }

        $this->testService->unlockTimeSkipping();

        try {
            return $next($method, $arg, $ctx);
        } finally {
            $this->testService->lockTimeSkipping();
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
}
