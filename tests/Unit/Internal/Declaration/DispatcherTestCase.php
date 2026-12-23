<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Declaration;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Internal\Declaration\Dispatcher\AutowiredPayloads;
use Temporal\Internal\Declaration\Dispatcher\Dispatcher;

#[CoversClass(Dispatcher::class)]
final class DispatcherTestCase extends TestCase
{
    public function testStaticClosureReturningNullIsInvokedOnce(): void
    {
        $calls = 0;
        $handler = static function () use (&$calls): void {
            ++$calls;
        };

        $dispatcher = new Dispatcher(new \ReflectionFunction($handler));

        self::assertNull($dispatcher->dispatch($this, []));
        self::assertSame(1, $calls);
    }

    public function testClosureKeepsItsStaticVariablesBetweenDispatches(): void
    {
        $handler = function (): int {
            static $calls = 0;
            return ++$calls;
        };

        $dispatcher = new Dispatcher(new \ReflectionFunction($handler));

        self::assertSame(
            [1, 2, 3],
            [$dispatcher->dispatch($this, []), $dispatcher->dispatch($this, []), $dispatcher->dispatch($this, [])],
        );
    }

    public function testAutowiredPayloadsWrapsATypeErrorFromTheBodyOutsideAWorkflowFiber(): void
    {
        $dispatcher = new AutowiredPayloads(new \ReflectionFunction(static fn(int $value): int => \strlen([])));

        try {
            $dispatcher->dispatch($this, [1]);
            self::fail('Expected the TypeError to be wrapped.');
        } catch (InvalidArgumentException $error) {
            self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $error->getMessage());
            self::assertInstanceOf(\TypeError::class, $error->getPrevious());
        }
    }
}
