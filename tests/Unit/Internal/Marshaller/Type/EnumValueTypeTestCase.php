<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\EnumValueType;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Tests\Unit\Internal\Marshaller\Type\Stub\IntBackedEnum;
use Temporal\Tests\Unit\Internal\Marshaller\Type\Stub\SimpleEnum;
use Temporal\Tests\Unit\Internal\Marshaller\Type\Stub\StringBackedEnum;

#[\Testo\Codecov\Covers(EnumValueType::class)]
final class EnumValueTypeTestCase
{
    #[\Testo\Test]
    public function testConstructorThrowsWithoutClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Enum is required');

        new EnumValueType($marshaller, null);
    }

    #[\Testo\Test]
    public function testConstructorThrowsForNonBackedEnum(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('must be an instance of BackedEnum');

        new EnumValueType($marshaller, SimpleEnum::class);
    }

    #[\Testo\Test]
    public function testParseBackedEnumInstance(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, StringBackedEnum::class);

        $result = $type->parse(StringBackedEnum::Foo, null);

        \Testo\Assert::same($result, StringBackedEnum::Foo);
    }

    #[\Testo\Test]
    public function testParseStringValue(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, StringBackedEnum::class);

        $result = $type->parse('bar', null);

        \Testo\Assert::same($result, StringBackedEnum::Bar);
    }

    #[\Testo\Test]
    public function testParseIntValue(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, IntBackedEnum::class);

        $result = $type->parse(2, null);

        \Testo\Assert::same($result, IntBackedEnum::Two);
    }

    #[\Testo\Test]
    public function testParseInvalidTypeThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, StringBackedEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(12.5, null);
    }

    #[\Testo\Test]
    public function testParseArrayThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, StringBackedEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(['value' => 'foo'], null);
    }

    #[\Testo\Test]
    public function testSerializeStringBacked(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, StringBackedEnum::class);

        $result = $type->serialize(StringBackedEnum::Foo);

        \Testo\Assert::same($result, 'foo');
    }

    #[\Testo\Test]
    public function testSerializeIntBacked(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumValueType($marshaller, IntBackedEnum::class);

        $result = $type->serialize(IntBackedEnum::One);

        \Testo\Assert::same($result, 1);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonEnumType(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);
        \Testo\Assert::null(EnumValueType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('string', true, false);
        \Testo\Assert::null(EnumValueType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullableEnum(): void
    {
        $property = $this->createPropertyWithType(StringBackedEnum::class, false, false);

        $rule = EnumValueType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, EnumValueType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullableEnum(): void
    {
        $property = $this->createPropertyWithType(StringBackedEnum::class, false, true);

        $rule = EnumValueType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(EnumValueType::makeRule($property));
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
