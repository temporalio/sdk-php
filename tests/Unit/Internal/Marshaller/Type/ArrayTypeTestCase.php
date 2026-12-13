<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\MarshallingRule;
use Temporal\Internal\Marshaller\Type\ArrayType;

#[\Testo\Codecov\Covers(ArrayType::class)]
final class ArrayTypeTestCase
{
    #[\Testo\Test]
    public function testMatchArray(): void
    {
        $type = $this->createReflectionNamedType('array');
        \Testo\Assert::true(ArrayType::match($type));
    }

    #[\Testo\Test]
    public function testMatchIterable(): void
    {
        $type = $this->createReflectionNamedType('iterable');
        \Testo\Assert::true(ArrayType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForString(): void
    {
        $type = $this->createReflectionNamedType('string');
        \Testo\Assert::false(ArrayType::match($type));
    }

    #[\Testo\Test]
    public function testParseNullReturnsEmptyArray(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ArrayType($marshaller);

        \Testo\Assert::same($type->parse(null, []), []);
    }

    #[\Testo\Test]
    public function testParseInvalidTypeThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ArrayType($marshaller);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('must be a type of array');

        $type->parse('not an array', []);
    }

    #[\Testo\Test]
    public function testParseArrayWithoutInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ArrayType($marshaller);

        \Testo\Assert::same($type->parse([1, 2, 3], []), [1, 2, 3]);
    }

    #[\Testo\Test]
    public function testParseArrayWithInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('unmarshal')->resolves(fn(array $data, object $obj) => (object) $data);
        $type = new ArrayType($marshaller, \stdClass::class);

        $result = $type->parse([['a' => 1], ['b' => 2]], []);

        \Testo\Assert::count($result, 2);
        \Testo\Assert::equals($result[0], (object) ['a' => 1]);
        \Testo\Assert::equals($result[1], (object) ['b' => 2]);
    }

    #[\Testo\Test]
    public function testSerializeArrayWithoutInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ArrayType($marshaller);

        \Testo\Assert::same($type->serialize([1, 2, 3]), [1, 2, 3]);
    }

    #[\Testo\Test]
    public function testSerializeWithInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('marshal')->resolves(fn(object $obj) => (array) $obj);
        $type = new ArrayType($marshaller, \stdClass::class);

        $result = $type->serialize([(object) ['a' => 1]]);

        \Testo\Assert::same($result, [['a' => 1]]);
    }

    #[\Testo\Test]
    public function testSerializeIterableWithoutInnerType(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new ArrayType($marshaller);

        $generator = (static function () {
            yield 'a';
            yield 'b';
        })();

        \Testo\Assert::same($type->serialize($generator), ['a', 'b']);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonArrayType(): void
    {
        $property = $this->createPropertyWithType('string', true, false);

        \Testo\Assert::null(ArrayType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullableArray(): void
    {
        $property = $this->createPropertyWithType('array', true, false);

        $rule = ArrayType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, ArrayType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullableArray(): void
    {
        $property = $this->createPropertyWithType('array', true, true);

        $rule = ArrayType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, \Temporal\Internal\Marshaller\Type\NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForIterableType(): void
    {
        $property = $this->createPropertyWithType('iterable', true, false);

        $rule = ArrayType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, ArrayType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(ArrayType::makeRule($property));
    }

    #[\Testo\Test]
    public function testConstructWithMarshallingRule(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $marshaller->allows('unmarshal')->resolves(fn(array $data, object $obj) => (object) $data);

        $rule = new MarshallingRule(type: \stdClass::class);
        $type = new ArrayType($marshaller, $rule);

        $result = $type->parse([['x' => 1]], []);
        \Testo\Assert::equals($result[0], (object) ['x' => 1]);
    }

    private function createReflectionNamedType(string $name): \ReflectionNamedType
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($name);
        return $type;
    }

    private function createPropertyWithType(string $typeName, bool $isBuiltin, bool $allowsNull): \ReflectionProperty
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($typeName);
        $type->allows('isBuiltin')->returns($isBuiltin);
        $type->allows('allowsNull')->returns($allowsNull);

        $property = new ReflectionPropertyFake($type);

        return $property;
    }
}
