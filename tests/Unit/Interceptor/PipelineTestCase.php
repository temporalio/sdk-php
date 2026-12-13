<?php

namespace Temporal\Tests\Unit\Interceptor;

use DateTimeInterface;
use stdClass;
use Temporal\Internal\Interceptor\Pipeline;

#[\Testo\Filter\Group('unit', 'interceptor')]
class PipelineTestCase
{
    /**
     * Check that all middleware are executed in correct order.
     */
    #[\Testo\Test]
    public function testSimplePipelineOrder(): void
    {
        $pipeline = Pipeline::prepare([
            fn (string $s, callable $next) => $next($s . 'a') . 'w',
            fn (string $s, callable $next) => $next($s . 'b') . 'x',
            fn (string $s, callable $next) => $next($s . 'c') . 'y',
            fn (string $s, callable $next) => $next($s . 'd') . 'z',
        ]);

        \Testo\Assert::same($pipeline->with(fn(string $i) => $i, '__invoke')('-'), '-abcdzyxw');
    }

    #[\Testo\Test]
    public function testPipelineMultipleArgs(): void
    {
        $middleware = static function (int $i, stdClass $dto, DateTimeInterface $date, callable $next): mixed {
            ++$i;
            return $next($i, $dto, $date);
        };

        $pipeline = Pipeline::prepare([
            $middleware,
            $middleware,
            $middleware,
            $middleware,
        ]);

        $int = $pipeline->with(
            fn(int $i, stdClass $class, DateTimeInterface $date) => $i,
            '__invoke',
        )(
            1,
            new stdClass(),
            new \DateTimeImmutable(),
        );

        \Testo\Assert::same($int, 5);
    }
}
