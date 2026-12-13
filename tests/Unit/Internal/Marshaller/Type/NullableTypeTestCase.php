<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Internal\Marshaller\Type\ArrayType;

#[\Testo\Codecov\Covers(NullableType::class)]
final class NullableTypeTestCase
{
    #[\Testo\Test]
    public function testParseNullReturnsNull(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new NullableType($marshaller);

        \Testo\Assert::null($type->parse(null, null));
    }

    #[\Testo\Test]
    public function testParseNonNullWithoutInnerTypeReturnsValue(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new NullableType($marshaller);

        \Testo\Assert::same($type->parse('hello', null), 'hello');
    }

    #[\Testo\Test]
    public function testParseNonNullWithInnerTypeDelegates(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new NullableType($marshaller, ArrayType::class);

        \Testo\Assert::same($type->parse([1, 2, 3], []), [1, 2, 3]);
    }

    #[\Testo\Test]
    public function testSerializeNullReturnsNull(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new NullableType($marshaller);

        \Testo\Assert::null($type->serialize(null));
    }

    #[\Testo\Test]
    public function testSerializeNonNullWithoutInnerTypeReturnsValue(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new NullableType($marshaller);

        \Testo\Assert::same($type->serialize('hello'), 'hello');
    }

    #[\Testo\Test]
    public function testSerializeNonNullWithInnerTypeDelegates(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new NullableType($marshaller, ArrayType::class);

        \Testo\Assert::same($type->serialize([1, 2]), [1, 2]);
    }
}
