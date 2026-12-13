<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\EnumType;
use Temporal\Internal\Marshaller\Type\NullableType;
use Temporal\Tests\Unit\Internal\Marshaller\Type\Stub\IntBackedEnum;
use Temporal\Tests\Unit\Internal\Marshaller\Type\Stub\SimpleEnum;
use Temporal\Tests\Unit\Internal\Marshaller\Type\Stub\StringBackedEnum;

#[\Testo\Codecov\Covers(EnumType::class)]
final class EnumTypeTestCase
{
    #[\Testo\Test]
    public function testConstructorThrowsWithoutClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Enum is required');

        new EnumType($marshaller, null);
    }

    #[\Testo\Test]
    public function testParseEnumInstance(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, StringBackedEnum::class);

        $result = $type->parse(StringBackedEnum::Foo, null);

        \Testo\Assert::same($result, StringBackedEnum::Foo);
    }

    #[\Testo\Test]
    public function testParseScalarValueForBackedEnum(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, StringBackedEnum::class);

        $result = $type->parse('foo', null);

        \Testo\Assert::same($result, StringBackedEnum::Foo);
    }

    #[\Testo\Test]
    public function testParseIntScalarValue(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, IntBackedEnum::class);

        $result = $type->parse(1, null);

        \Testo\Assert::same($result, IntBackedEnum::One);
    }

    #[\Testo\Test]
    public function testParseArrayWithValueKey(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, StringBackedEnum::class);

        $result = $type->parse(['value' => 'bar'], null);

        \Testo\Assert::same($result, StringBackedEnum::Bar);
    }

    #[\Testo\Test]
    public function testParseArrayWithNameKey(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        $result = $type->parse(['name' => 'Alpha'], null);

        \Testo\Assert::same($result, SimpleEnum::Alpha);
    }

    #[\Testo\Test]
    public function testParseArrayWithValueKeyTakesPrecedenceOverName(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, StringBackedEnum::class);

        $result = $type->parse(['value' => 'foo', 'name' => 'Bar'], null);

        \Testo\Assert::same($result, StringBackedEnum::Foo);
    }

    #[\Testo\Test]
    public function testParseNonScalarNonArrayNonObjectThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        // null is not scalar, not array, not object matching the enum
        $type->parse(null, null);
    }

    #[\Testo\Test]
    public function testParseScalarOnNonBackedEnumThrowsError(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        // SimpleEnum is non-backed and doesn't have from()
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unsupported enum value type. ');

        $type->parse('Alpha', null);
    }

    #[\Testo\Test]
    public function testParseScalarOnNonBackedEnumThrowsError2(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        // SimpleEnum is non-backed and doesn't have from()
        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Unsupported enum value type. ');

        $type->parse(['value' => 'Alpha'], null);
    }

    #[\Testo\Test]
    public function testParseArrayWithoutValueOrNameThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(['unknown' => 'x'], null);
    }

    #[\Testo\Test]
    public function testSerializeBackedEnum(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, StringBackedEnum::class);

        $result = $type->serialize(StringBackedEnum::Foo);

        \Testo\Assert::same($result, ['name' => 'Foo', 'value' => 'foo']);
    }

    #[\Testo\Test]
    public function testSerializeSimpleEnum(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        $result = $type->serialize(SimpleEnum::Alpha);

        \Testo\Assert::same($result, ['name' => 'Alpha']);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonEnumType(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);
        \Testo\Assert::null(EnumType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('string', true, false);
        \Testo\Assert::null(EnumType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullableEnum(): void
    {
        $property = $this->createPropertyWithType(StringBackedEnum::class, false, false);

        $rule = EnumType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, EnumType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullableEnum(): void
    {
        $property = $this->createPropertyWithType(StringBackedEnum::class, false, true);

        $rule = EnumType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testParseFloatScalarThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, IntBackedEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(1.5, null);
    }

    #[\Testo\Test]
    public function testParseBoolScalarThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, IntBackedEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(true, null);
    }

    #[\Testo\Test]
    public function testParseArrayWithNonStringNonIntValueThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, StringBackedEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(['value' => 1.5], null);
    }

    #[\Testo\Test]
    public function testParseArrayWithNonStringNameThrows(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, SimpleEnum::class);

        \Testo\Expect::exception(\InvalidArgumentException::class)->withMessageContaining('Invalid Enum value');

        $type->parse(['name' => 123], null);
    }

    #[\Testo\Test]
    public function testParseArrayWithIntValueKey(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new EnumType($marshaller, IntBackedEnum::class);

        $result = $type->parse(['value' => 1], null);

        \Testo\Assert::same($result, IntBackedEnum::One);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(EnumType::makeRule($property));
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
