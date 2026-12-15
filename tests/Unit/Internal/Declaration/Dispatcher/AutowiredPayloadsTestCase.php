<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Declaration\Dispatcher;

use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Internal\Declaration\Dispatcher\AutowiredPayloads;

final class AutowiredPayloadsTestCase extends TestCase
{
    public function testArgumentOfWrongTypeIsRejected(): void
    {
        $error = $this->resolve(new \ReflectionMethod($this, 'handler'), [[]]);

        self::assertSame(InvalidArgumentException::class, $error::class);
        self::assertSame(self::class . '::handler(): Argument #1 ($value) must be of type string, array given', $error->getMessage());
    }

    public function testTypeErrorFromBodyIsKept(): void
    {
        $dispatcher = new AutowiredPayloads(new \ReflectionMethod($this, 'handler'));

        try {
            $dispatcher->dispatch($this, ['']);
            self::fail('The handler did not throw.');
        } catch (\TypeError $e) {
            self::assertSame(\TypeError::class, $e::class);
            self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $e->getMessage());
        }
    }

    public function handler(string $value): int
    {
        return \strlen([]);
    }

    private function resolve(\ReflectionFunctionAbstract $function, array $values): \Throwable
    {
        try {
            (new AutowiredPayloads($function))->resolveArguments(EncodedValues::fromValues($values));
        } catch (\Throwable $e) {
            return $e;
        }

        self::fail('The arguments were resolved.');
    }
}
