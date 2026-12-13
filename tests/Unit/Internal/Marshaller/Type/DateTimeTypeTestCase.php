<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Marshaller\Type;

use Google\Protobuf\Timestamp;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\Type\DateTimeType;
use Temporal\Internal\Marshaller\Type\NullableType;

#[\Testo\Codecov\Covers(DateTimeType::class)]
final class DateTimeTypeTestCase
{
    #[\Testo\Test]
    public function testMatchDateTimeImmutable(): void
    {
        $type = $this->createReflectionNamedType(\DateTimeImmutable::class, false);
        \Testo\Assert::true(DateTimeType::match($type));
    }

    #[\Testo\Test]
    public function testMatchDateTime(): void
    {
        $type = $this->createReflectionNamedType(\DateTime::class, false);
        \Testo\Assert::true(DateTimeType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForBuiltin(): void
    {
        $type = $this->createReflectionNamedType('string', true);
        \Testo\Assert::false(DateTimeType::match($type));
    }

    #[\Testo\Test]
    public function testMatchReturnsFalseForNonDateTime(): void
    {
        $type = $this->createReflectionNamedType(\stdClass::class, false);
        \Testo\Assert::false(DateTimeType::match($type));
    }

    #[\Testo\Test]
    public function testParseString(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateTimeType($marshaller);

        $result = $type->parse('2020-01-01T00:00:00+00:00', null);
        \Testo\Assert::instanceOf($result, \DateTimeInterface::class);
        \Testo\Assert::same($result->format('Y-m-d'), '2020-01-01');
    }

    #[\Testo\Test]
    public function testSerializeDefaultFormat(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateTimeType($marshaller);

        $result = $type->serialize(new \DateTimeImmutable('2020-01-01T12:00:00+00:00'));
        \Testo\Assert::string($result);
        \Testo\Assert::same($result, '2020-01-01T12:00:00+00:00');
    }

    #[\Testo\Test]
    public function testSerializeTimestampFormat(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateTimeType($marshaller, format: Timestamp::class);

        $dt = new \DateTimeImmutable('2020-01-01T00:00:00+00:00');
        $result = $type->serialize($dt);

        \Testo\Assert::instanceOf($result, Timestamp::class);
        \Testo\Assert::same($result->getSeconds(), $dt->getTimestamp());
    }

    #[\Testo\Test]
    public function testSerializeCustomFormat(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateTimeType($marshaller, format: 'Y-m-d');

        $result = $type->serialize(new \DateTimeImmutable('2020-06-15T12:00:00+00:00'));
        \Testo\Assert::same($result, '2020-06-15');
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonDateTimeType(): void
    {
        $property = $this->createPropertyWithType(\stdClass::class, false, false);

        \Testo\Assert::null(DateTimeType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForBuiltinType(): void
    {
        $property = $this->createPropertyWithType('string', true, false);

        \Testo\Assert::null(DateTimeType::makeRule($property));
    }

    #[\Testo\Test]
    public function testMakeRuleForNonNullableDateTime(): void
    {
        $property = $this->createPropertyWithType(\DateTimeImmutable::class, false, false);

        $rule = DateTimeType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, DateTimeType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleForNullableDateTime(): void
    {
        $property = $this->createPropertyWithType(\DateTimeImmutable::class, false, true);

        $rule = DateTimeType::makeRule($property);

        \Testo\Assert::notNull($rule);
        \Testo\Assert::same($rule->type, NullableType::class);
    }

    #[\Testo\Test]
    public function testMakeRuleReturnsNullForNonReflectionNamedType(): void
    {
        $property = new ReflectionPropertyFake(null);

        \Testo\Assert::null(DateTimeType::makeRule($property));
    }

    #[\Testo\Test]
    public function testParseWithSpecificClass(): void
    {
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $type = new DateTimeType($marshaller, \DateTimeImmutable::class);

        $result = $type->parse('2021-01-01T00:00:00+00:00', null);
        \Testo\Assert::instanceOf($result, \DateTimeImmutable::class);
    }

    private function createReflectionNamedType(string $name, bool $isBuiltin): \ReflectionNamedType
    {
        $type = \JMac\Testing\Double::for(\ReflectionNamedType::class);
        $type->allows('getName')->returns($name);
        $type->allows('isBuiltin')->returns($isBuiltin);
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
