<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use Temporal\Interceptor\WorkflowOutboundCalls\SideEffectInput;
use Temporal\Testing\MockSideEffectInterceptor;
use Temporal\Worker\ChildWorkflowInvocationCache\InMemoryChildWorkflowInvocationCache;

final class MockSideEffectInterceptorTestCase
{
    #[\Testo\Test]
    public function testRunsRealClosureWhenNoExpectation(): void
    {
        $cache = new InMemoryChildWorkflowInvocationCache();
        $interceptor = new MockSideEffectInterceptor($cache);

        $result = $interceptor->sideEffect(
            new SideEffectInput(static fn(): int => 7),
            $this->realClosure(),
        );

        \Testo\Assert::same($result, 7);
    }

    #[\Testo\Test]
    public function testConsumesExpectationsInOrderThenFallsBackToRealClosure(): void
    {
        $cache = new InMemoryChildWorkflowInvocationCache();
        $cache->saveSideEffect(100);
        $cache->saveSideEffect(200);

        $interceptor = new MockSideEffectInterceptor($cache);
        $input = new SideEffectInput(static fn(): int => 7);

        \Testo\Assert::same($interceptor->sideEffect($input, $this->realClosure()), 100);
        \Testo\Assert::same($interceptor->sideEffect($input, $this->realClosure()), 200);
        \Testo\Assert::same($interceptor->sideEffect($input, $this->realClosure()), 7);
    }

    private function realClosure(): callable
    {
        return static fn(SideEffectInput $input): mixed => ($input->callable)();
    }
}
