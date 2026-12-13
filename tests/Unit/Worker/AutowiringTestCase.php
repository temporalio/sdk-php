<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker;

use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\JsonConverter;
use Temporal\Internal\Declaration\Dispatcher\AutowiredPayloads;

function global_function(): int
{
    return 0xDEAD_BEEF;
}

#[\Testo\Filter\Group('unit', 'worker')]
class AutowiringTestCase extends AbstractWorker
{
    public static function staticMethod(): int
    {
        return global_function();
    }

    public static function reflectionDataProvider(): array
    {
        $instance = (new \ReflectionClass(static::class))->newInstanceWithoutConstructor();

        return [
            // Instance Method
            static::class . '->instanceMethod' => [new \ReflectionMethod($instance, 'instanceMethod')],

            // Static Method
            static::class . '::staticMethod' => [new \ReflectionMethod(static::class, 'staticMethod')],

            // Function
            __NAMESPACE__ . '\\global_function' => [new \ReflectionFunction(__NAMESPACE__ . '\\global_function')],
        ];
    }

    public static function instanceMethod(): int
    {
        return global_function();
    }

    #[\Testo\Assert\ExpectNoAssertions]
    #[\Testo\Data\DataProvider('reflectionDataProvider')]
    #[\Testo\Test]
    public function testCreation(\ReflectionFunctionAbstract $fn): void
    {

        new AutowiredPayloads($fn, new DataConverter());
    }
    #[\Testo\Data\DataProvider('reflectionDataProvider')]
    #[\Testo\Test]
    public function testInstanceCallMethodInvocation(\ReflectionFunctionAbstract $fn): void
    {
        $handler = new AutowiredPayloads($fn, new DataConverter(new JsonConverter()));

        // If the static context is required, then the method invocation with
        // "this" context should return an BadMethodCallException error.
        if ($handler->isStaticContextRequired()) {
            \Testo\Expect::exception(\BadMethodCallException::class);
        }

        \Testo\Assert::same($handler->dispatch($this, []), 0xDEAD_BEEF);
    }
}
