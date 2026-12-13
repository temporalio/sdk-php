<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\AssocArrayType;

#[\Testo\Codecov\Covers(AssocArrayType::class)]
final class AssocArrayTypeTestCase
{
    #[\Testo\Test]
    public function testParseArrayWithoutInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new AssocArrayType($marshaller);

        \Testo\Assert::same($type->parse(['a' => 1, 'b' => 2], null), ['a' => 1, 'b' => 2]);
    }

    #[\Testo\Test]
    public function testParseNonArrayThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new AssocArrayType($marshaller);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('must be a type of array');

        $type->parse('not an array', null);
    }

    #[\Testo\Test]
    public function testParseWithInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('unmarshal')->resolves(fn(array $data, object $obj) => (object) $data);
        $type = new AssocArrayType($marshaller, \stdClass::class);

        $result = $type->parse(['key' => ['foo' => 'bar']], []);

        \Testo\Assert::array($result);
        \Testo\Assert::count($result, 1);
        \Testo\Assert::equals($result['key'], (object) ['foo' => 'bar']);
    }

    #[\Testo\Test]
    public function testSerializeArrayWithoutInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new AssocArrayType($marshaller);

        $result = $type->serialize(['a' => 1, 'b' => 2]);

        \Testo\Assert::equals($result, (object) ['a' => 1, 'b' => 2]);
    }

    #[\Testo\Test]
    public function testSerializeWithInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('marshal')->resolves(fn(object $obj) => (array) $obj);
        $type = new AssocArrayType($marshaller, \stdClass::class);

        $result = $type->serialize(['key' => (object) ['foo' => 'bar']]);

        \Testo\Assert::equals($result, (object) ['key' => ['foo' => 'bar']]);
    }

    #[\Testo\Test]
    public function testSerializeIterableWithoutInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new AssocArrayType($marshaller);

        $generator = (static function () {
            yield 'a' => 1;
            yield 'b' => 2;
        })();

        $result = $type->serialize($generator);

        \Testo\Assert::equals($result, (object) ['a' => 1, 'b' => 2]);
    }
}
