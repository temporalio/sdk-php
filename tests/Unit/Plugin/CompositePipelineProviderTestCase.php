<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Interceptor\PipelineProvider;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Interceptor\Interceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Plugin\CompositePipelineProvider;

#[\Testo\Filter\Group('unit', 'plugin')]
class CompositePipelineProviderTestCase
{
    #[\Testo\Test]
    public function testNoPluginInterceptorsUsesBaseProvider(): void
    {
        $interceptor = new TestInvokeInterceptor('A');

        $baseProvider = new SimplePipelineProvider([$interceptor]);
        $composite = new CompositePipelineProvider([], $baseProvider);

        $pipeline = $composite->getPipeline(TestInvokeInterceptor::class);
        /** @see TestInvokeInterceptor::__invoke() */
        $result = $pipeline->with(static fn(string $s) => $s, '__invoke')('_');

        \Testo\Assert::same($result, '_A');
    }

    #[\Testo\Test]
    public function testPluginInterceptorsPrependedToSimpleProvider(): void
    {
        $first = new TestOrderInterceptor('1');
        $second = new TestOrderInterceptor('2');

        $baseProvider = new SimplePipelineProvider([$second]);
        $composite = new CompositePipelineProvider([$first], $baseProvider);

        $pipeline = $composite->getPipeline(TestOrderInterceptor::class);
        /** @see TestOrderInterceptor::handle() */
        $result = $pipeline->with(static fn(string $s) => $s, 'handle')('_');

        // Plugin interceptor ($first) runs before base ($second)
        \Testo\Assert::same($result, '_12');
    }

    #[\Testo\Test]
    public function testPipelineCaching(): void
    {
        $composite = new CompositePipelineProvider([], new SimplePipelineProvider());

        $pipeline1 = $composite->getPipeline(TestOrderInterceptor::class);
        $pipeline2 = $composite->getPipeline(TestOrderInterceptor::class);

        \Testo\Assert::same($pipeline2, $pipeline1);
    }

    #[\Testo\Test]
    public function testCustomPipelineProviderWithPluginInterceptors(): void
    {
        // Custom provider that doesn't extend SimplePipelineProvider
        $customProvider = new class implements PipelineProvider {
            public function getPipeline(string $interceptorClass): Pipeline
            {
                return Pipeline::prepare([new TestOrderInterceptor('B')]);
            }
        };

        $interceptor = new TestOrderInterceptor('P');
        $composite = new CompositePipelineProvider([$interceptor], $customProvider);

        $pipeline = $composite->getPipeline(TestOrderInterceptor::class);
        /** @see TestOrderInterceptor::handle() */
        $result = $pipeline->with(static fn(string $s) => $s, 'handle')('_');

        // Plugin interceptor (P) runs before base provider interceptor (B)
        \Testo\Assert::same($result, '_PB');
    }

    #[\Testo\Test]
    public function testCustomProviderInterceptorsNotLostWhenPluginsPresent(): void
    {
        // Regression: custom provider's interceptors must NOT be silently dropped
        // when plugin interceptors are also present.
        $customProvider = new class implements PipelineProvider {
            public function getPipeline(string $interceptorClass): Pipeline
            {
                return Pipeline::prepare([
                    new TestOrderInterceptor('C1'),
                    new TestOrderInterceptor('C2'),
                ]);
            }
        };

        $composite = new CompositePipelineProvider(
            [new TestOrderInterceptor('P1'), new TestOrderInterceptor('P2')],
            $customProvider,
        );

        $pipeline = $composite->getPipeline(TestOrderInterceptor::class);
        $result = $pipeline->with(static fn(string $s) => $s, 'handle')('_');

        // All four interceptors must run: plugin first (P1, P2), then custom (C1, C2)
        \Testo\Assert::same($result, '_P1P2C1C2');
    }

    #[\Testo\Test]
    public function testEmptyPluginInterceptorsWithCustomProvider(): void
    {
        $customProvider = new class implements PipelineProvider {
            public function getPipeline(string $interceptorClass): Pipeline
            {
                return Pipeline::prepare([new TestOrderInterceptor('X')]);
            }
        };

        $composite = new CompositePipelineProvider([], $customProvider);
        $pipeline = $composite->getPipeline(TestOrderInterceptor::class);
        /** @see TestOrderInterceptor::handle() */
        $result = $pipeline->with(static fn(string $s) => $s, 'handle')('_');

        \Testo\Assert::same($result, '_X');
    }
}

/**
 * Test interceptor that appends a tag to the input string.
 * @internal
 */
class TestOrderInterceptor implements Interceptor
{
    public function __construct(private readonly string $tag) {}

    public function handle(string $s, callable $next): string
    {
        return $next($s . $this->tag);
    }
}

/**
 * Test interceptor using __invoke.
 * @internal
 */
class TestInvokeInterceptor implements Interceptor
{
    public function __construct(private readonly string $tag) {}

    public function __invoke(string $s, callable $next): string
    {
        return $next($s . $this->tag);
    }
}
